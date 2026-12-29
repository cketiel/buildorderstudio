//! The game's own graphics for the big map, read from the StarCraft installed on this computer.
//!
//! Nothing of the game is copied to disk. A background thread opens the installation and reads the ground of a
//! map and the sprites asked for; [`WM_ART`] tells the window that something arrived. Without an installation
//! the map is drawn with the average colour of each tile and the program's own small sprites.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use maps::{MapId, Table, Terrain};
use replay::ids::UnitType;
use replay::position::TILE_SIZE;
use sc_data::casc::{DEFAULT_INSTALLATION, Storage};
use sc_data::sprite::{Sprite, SpriteReader};
use sc_data::tileset::{TILE_PIXELS, Tileset};
use windows::Win32::Foundation::{ERROR_SUCCESS, HWND, LPARAM, WPARAM};
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6432KEY, RegGetValueW};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows::core::w;

use crate::platform::gfx::Picture;

/// Posted to the window when graphics arrive.
pub(crate) const WM_ART: u32 = WM_APP + 2;

/// How long the installation stays open with nothing to read: its index takes memory, opening it, a moment.
const IDLE: Duration = Duration::from_secs(5);
/// Times a tile's picture is halved for the smaller zooms: 32, 16 and 8 pixels.
const REDUCTIONS: usize = 3;

/// A picture as Direct2D takes it: premultiplied blue, green, red and alpha.
type Bgra = Vec<u8>;

/// The ground of a map, ready to be drawn at any zoom.
pub(crate) struct Ground {
    /// The map it is of.
    pub map: MapId,
    tileset: Tileset,
    /// The smaller pictures of the tiles the map uses, by tile: 32, 16 and 8 pixels a side.
    reduced: HashMap<u16, [Bgra; REDUCTIONS]>,
}

impl Ground {
    fn read(storage: &Storage, terrain: &Terrain) -> sc_data::Result<Ground> {
        let tileset = Tileset::read(storage, terrain.tileset().into())?;
        let used: HashSet<u16> = terrain.tiles().iter().copied().collect();
        let reduced = used
            .into_iter()
            .filter_map(|tile| {
                let half = halved(&bgra(&tileset, tile)?, TILE_PIXELS, TILE_PIXELS);
                let quarter = halved(&half, TILE_PIXELS / 2, TILE_PIXELS / 2);
                let eighth = halved(&quarter, TILE_PIXELS / 4, TILE_PIXELS / 4);
                Some((tile, [half, quarter, eighth]))
            })
            .collect();
        Ok(Ground { map: terrain.id(), tileset, reduced })
    }

    /// A rectangle of the map as one picture, with tiles of [`TILE_PIXELS`] halved `level` times; what is
    /// outside the map stays black.
    pub(crate) fn picture(&self, terrain: &Terrain, (left, top): (usize, usize), side: usize, level: usize) -> Bgra {
        let pixels = TILE_PIXELS >> level;
        let row = side * pixels * 4;
        let mut out = vec![0; row * side * pixels];
        for y in 0..side.min(usize::from(terrain.height()).saturating_sub(top)) {
            for x in 0..side.min(usize::from(terrain.width()).saturating_sub(left)) {
                let Some(&tile) = terrain.tiles().get((top + y) * usize::from(terrain.width()) + left + x) else { continue };
                let whole;
                let picture = if level == 0 {
                    let Some(p) = bgra(&self.tileset, tile) else { continue };
                    whole = p;
                    &whole
                } else {
                    let Some(p) = self.reduced.get(&tile) else { continue };
                    &p[level - 1]
                };
                for (i, line) in picture.chunks_exact(pixels * 4).enumerate() {
                    let at = (y * pixels + i) * row + x * pixels * 4;
                    out[at..at + line.len()].copy_from_slice(line);
                }
            }
        }
        out
    }
}

/// The most times the pictures of the ground can be halved.
pub(crate) const GROUND_LEVELS: usize = REDUCTIONS;

fn bgra(tileset: &Tileset, tile: u16) -> Option<Bgra> {
    Some(tileset.picture(tile)?.pixels.as_chunks::<4>().0.iter().flat_map(|&[r, g, b, _]| [b, g, r, 255]).collect())
}

/// A picture at half its size, each pixel the average of four. An odd edge is left out.
fn halved(pixels: &[u8], width: usize, height: usize) -> Bgra {
    let mut out = Vec::with_capacity(pixels.len() / 4);
    for y in 0..height / 2 {
        for x in 0..width / 2 {
            let at = (y * 2 * width + x * 2) * 4;
            for channel in 0..4 {
                let sum: u32 = [0, 4, width * 4, width * 4 + 4].iter().map(|d| u32::from(pixels[at + d + channel])).sum();
                out.push((sum / 4) as u8);
            }
        }
    }
    out
}

/// A sprite in a player's colour, at the size a zoom needs.
pub(crate) struct Tinted {
    pub pixels: Bgra,
    pub width: usize,
    pub height: usize,
}

/// A sprite tinted as the game does and halved `level` times.
pub(crate) fn tinted(sprite: &Sprite, color: u32, level: usize) -> Tinted {
    let team = [color & 0xff, (color >> 8) & 0xff, (color >> 16) & 0xff];
    let mut pixels = Vec::with_capacity(sprite.pixels.len() * 4);
    for &[r, g, b, alpha, mask] in &sprite.pixels {
        let (alpha, mask) = (u32::from(alpha), u32::from(mask));
        for (value, team) in [b, g, r].into_iter().map(u32::from).zip(team) {
            let value = (value * (255 - mask) + value * team / 255 * mask) / 255;
            pixels.push((value * alpha / 255) as u8);
        }
        pixels.push(alpha as u8);
    }
    let (mut width, mut height) = (sprite.width, sprite.height);
    for _ in 0..level {
        if width < 2 || height < 2 {
            break;
        }
        pixels = halved(&pixels, width, height);
        (width, height) = (width / 2, height / 2);
    }
    Tinted { pixels, width, height }
}

/// Pixels of a tile in the pictures of whole maps, and how many times a tile is halved to get there.
const SMALL_TILE: usize = 4;
const SMALL_LEVEL: usize = (TILE_PIXELS / SMALL_TILE).ilog2() as usize;

/// What the pictures of the known maps are made of: their tiles, [`SMALL_TILE`] pixels a side, by tileset.
#[derive(Default)]
struct SmallTiles(HashMap<u8, HashMap<u16, Bgra>>);

impl SmallTiles {
    /// Reads the tiles the known maps use, and says what stands on them.
    fn read(storage: &Storage) -> (SmallTiles, HashSet<UnitType>) {
        let (mut used, mut kinds) = (HashMap::<u8, HashSet<u16>>::new(), HashSet::new());
        for terrain in Table::builtin().maps().iter().map(Terrain::of_known) {
            used.entry(terrain.tileset()).or_default().extend(terrain.tiles());
            kinds.extend(terrain.neutrals().iter().map(|n| n.kind));
        }
        let read = |(era, tiles): (u8, HashSet<u16>)| {
            let tileset = Tileset::read(storage, era.into()).ok()?;
            let small = |tile: u16| {
                let whole = bgra(&tileset, tile)?;
                Some((tile, (0..SMALL_LEVEL).fold(whole, |picture, level| halved(&picture, TILE_PIXELS >> level, TILE_PIXELS >> level))))
            };
            Some((era, tiles.into_iter().filter_map(small).collect()))
        };
        (SmallTiles(used.into_iter().filter_map(read).collect()), kinds)
    }
}

/// Puts a sprite over a picture `width` pixels wide, with its top left corner at a pixel; what falls outside is left out.
fn put_over(picture: &mut [u8], width: usize, sprite: &Tinted, (left, top): (i32, i32)) {
    let height = picture.len() / 4 / width;
    for (y, line) in sprite.pixels.chunks_exact(sprite.width * 4).enumerate() {
        for (x, pixel) in line.as_chunks::<4>().0.iter().enumerate() {
            let at = |from: i32, by: usize, end: usize| usize::try_from(from + by as i32).ok().filter(|&at| at < end);
            let (Some(x), Some(y)) = (at(left, x, width), at(top, y, height)) else { continue };
            let under = &mut picture[(y * width + x) * 4..][..4];
            let seen = 255 - u32::from(pixel[3]);
            for (under, over) in under.iter_mut().zip(pixel) {
                *under = (u32::from(*under) * seen / 255 + u32::from(*over)).min(255) as u8;
            }
        }
    }
}

/// What the window asks the reader for.
enum Request {
    /// What the pictures of the known maps need.
    Small,
    Ground(Box<Terrain>),
    Sprite(UnitType),
}

/// What the reader answers.
enum Answer {
    /// There is no StarCraft here, or it cannot be read.
    NoGame,
    /// The ground of a map; `None` when it cannot be read.
    Ground(MapId, Option<Box<Ground>>),
    Sprite(UnitType, Option<Sprite>),
    Small(SmallTiles, Vec<(UnitType, Option<Sprite>)>),
}

/// The graphics read so far, and the thread that reads them.
#[derive(Default)]
pub(crate) struct GameArt {
    reader: Option<(Sender<Request>, Receiver<Answer>)>,
    ground: Option<Box<Ground>>,
    /// The map whose ground was asked for last.
    asked: Option<MapId>,
    /// The sprites asked for; `None` while they do not arrive, and for good when there is none.
    sprites: HashMap<UnitType, Option<Sprite>>,
    small: Option<SmallTiles>,
    has_asked_small: bool,
    no_game: bool,
    /// Requests not answered yet.
    pending: usize,
}

impl GameArt {
    /// Asks for what a map needs and is not here yet.
    pub(crate) fn want(&mut self, window: HWND, terrain: &Terrain, sprites: impl Iterator<Item = UnitType>) {
        if self.no_game {
            return;
        }
        if !terrain.tiles().is_empty() && self.asked != Some(terrain.id()) {
            self.asked = Some(terrain.id());
            self.ground = None;
            self.ask(window, Request::Ground(Box::new(terrain.clone())));
        }
        for kind in sprites {
            if let Entry::Vacant(new) = self.sprites.entry(kind) {
                new.insert(None);
                self.ask(window, Request::Sprite(kind));
            }
        }
    }

    /// Asks for what the pictures of the known maps need, once.
    pub(crate) fn want_small(&mut self, window: HWND) {
        if !self.no_game && !self.has_asked_small {
            self.has_asked_small = true;
            self.ask(window, Request::Small);
        }
    }

    /// Whether the pictures of the known maps can be made.
    pub(crate) fn has_small(&self) -> bool {
        self.small.is_some()
    }

    /// How many times the picture of a map can be halved when a tile takes `tile` pixels of the screen.
    pub(crate) fn small_level(tile: f32) -> usize {
        usize::from(tile <= (SMALL_TILE / 2) as f32)
    }

    /// The picture of a whole known map with its resources, halved `level` times.
    pub(crate) fn small_picture(&self, terrain: &Terrain, level: usize) -> Picture {
        let (columns, rows) = (usize::from(terrain.width()), usize::from(terrain.height()));
        let (width, height) = (columns * SMALL_TILE, rows * SMALL_TILE);
        let mut pixels = vec![0; width * height * 4];
        let tiles = self.small.as_ref().and_then(|small| small.0.get(&terrain.tileset()));
        for (i, tile) in terrain.tiles().iter().enumerate() {
            let Some(picture) = tiles.and_then(|tiles| tiles.get(tile)) else { continue };
            let corner = (i / columns * SMALL_TILE * width + i % columns * SMALL_TILE) * 4;
            for (y, line) in picture.as_chunks::<{ SMALL_TILE * 4 }>().0.iter().enumerate() {
                let at = corner + y * width * 4;
                pixels[at..at + line.len()].copy_from_slice(line);
            }
        }
        let halvings = (TILE_PIXELS / SMALL_TILE) as f32;
        let place = |at: u32, offset: f32| (at as f32 / TILE_SIZE as f32 * SMALL_TILE as f32 + offset / halvings).round() as i32;
        let mut made = HashMap::new();
        for neutral in terrain.neutrals() {
            let Some(sprite) = self.sprite(neutral.kind) else { continue };
            let small = made.entry(neutral.kind).or_insert_with(|| tinted(sprite, 0, SMALL_LEVEL));
            put_over(&mut pixels, width, small, (place(neutral.position.x, sprite.left), place(neutral.position.y, sprite.top)));
        }
        let pixels = (0..level).fold(pixels, |pixels, level| halved(&pixels, width >> level, height >> level));
        Picture { pixels, width: (width >> level) as u32, height: (height >> level) as u32 }
    }

    fn ask(&mut self, window: HWND, request: Request) {
        let (requests, _) = self.reader.get_or_insert_with(|| {
            let (requests, asked) = channel();
            let (answers, read) = channel();
            let window = window.0 as isize;
            std::thread::spawn(move || serve(&asked, &answers, window));
            (requests, read)
        });
        // The thread only ends when this end is dropped, or without a game to read.
        let _ = requests.send(request);
        self.pending += 1;
    }

    /// Takes what the reader has left; the window calls it on [`WM_ART`].
    pub(crate) fn receive(&mut self) {
        let Some((_, answers)) = &self.reader else { return };
        for answer in answers.try_iter() {
            self.pending = self.pending.saturating_sub(1);
            match answer {
                Answer::NoGame => self.no_game = true,
                Answer::Ground(map, ground) if self.asked == Some(map) => self.ground = ground,
                Answer::Ground(..) => {}
                Answer::Sprite(kind, sprite) => {
                    self.sprites.insert(kind, sprite);
                }
                Answer::Small(tiles, sprites) => {
                    self.small = Some(tiles);
                    self.sprites.extend(sprites);
                }
            }
        }
    }

    /// The ground of a map, if it is here.
    pub(crate) fn ground(&self, map: MapId) -> Option<&Ground> {
        self.ground.as_deref().filter(|g| g.map == map)
    }

    /// The sprite of a building or a resource, if it is here.
    pub(crate) fn sprite(&self, kind: UnitType) -> Option<&Sprite> {
        self.sprites.get(&kind)?.as_ref()
    }

    /// Whether nothing asked for is still to come.
    pub(crate) fn is_ready(&self) -> bool {
        self.no_game || self.pending == 0
    }

    /// Whether the game was looked for and not found.
    pub(crate) fn is_without_game(&self) -> bool {
        self.no_game
    }

    /// Frees the ground: no map is shown.
    pub(crate) fn forget_ground(&mut self) {
        self.ground = None;
        self.asked = None;
    }
}

/// Answers the requests until the window's end is dropped.
fn serve(requests: &Receiver<Request>, answers: &Sender<Answer>, window: isize) {
    let answer = |a: Answer| {
        let sent = answers.send(a).is_ok();
        // SAFETY: posting a message has no memory requirements; a closed window just drops it.
        unsafe {
            let _ = PostMessageW(Some(HWND(window as *mut _)), WM_ART, WPARAM(0), LPARAM(0));
        }
        sent
    };
    while let Ok(first) = requests.recv() {
        let Some(storage) = installation().and_then(|root| Storage::open(&root).ok()) else {
            answer(Answer::NoGame);
            return;
        };
        let sprites = SpriteReader::new(&storage).ok();
        let sprite = |kind: UnitType| sprites.as_ref().and_then(|s| s.read(kind.index()).ok());
        let mut next = Ok(first);
        loop {
            let request = match next {
                Ok(request) => request,
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            let sent = match request {
                Request::Ground(terrain) => answer(Answer::Ground(terrain.id(), Ground::read(&storage, &terrain).ok().map(Box::new))),
                Request::Sprite(kind) => answer(Answer::Sprite(kind, sprite(kind))),
                Request::Small => {
                    let (tiles, kinds) = SmallTiles::read(&storage);
                    answer(Answer::Small(tiles, kinds.into_iter().map(|kind| (kind, sprite(kind))).collect()))
                }
            };
            if !sent {
                return;
            }
            next = requests.recv_timeout(IDLE);
        }
    }
}

/// The folder of the StarCraft installed, if there is one. `BUILDORDERSTUDIO_STARCRAFT` names another, for
/// tests and captures.
fn installation() -> Option<PathBuf> {
    let is_game = |root: &PathBuf| root.join(".build.info").is_file();
    if let Some(root) = std::env::var_os("BUILDORDERSTUDIO_STARCRAFT") {
        return Some(PathBuf::from(root)).filter(is_game);
    }
    registered().filter(is_game).or_else(|| Some(Path::new(DEFAULT_INSTALLATION).to_path_buf()).filter(is_game))
}

/// The folder the game's installer wrote in the registry.
fn registered() -> Option<PathBuf> {
    let mut buffer = [0u16; 1024];
    let mut size = u32::try_from(std::mem::size_of_val(&buffer)).ok()?;
    // SAFETY: the names are literals; `buffer` and `size` are locals, and `size` holds the bytes of `buffer`.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\StarCraft"),
            w!("InstallLocation"),
            RRF_RT_REG_SZ | RRF_SUBKEY_WOW6432KEY,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let length = buffer.iter().position(|&c| c == 0)?;
    Some(PathBuf::from(String::from_utf16_lossy(&buffer[..length])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halving_averages_four_pixels() {
        let row = [[0, 0, 0, 255], [40, 80, 120, 255], [9, 9, 9, 9]].concat();
        assert_eq!(halved(&[row.clone(), row].concat(), 3, 2), [20, 40, 60, 255]);
    }

    #[test]
    fn a_sprite_goes_over_a_picture_and_is_cut_at_its_edges() {
        let mut picture = [[100, 100, 100, 255]; 4].concat();
        let sprite = Tinted { pixels: [[9, 9, 9, 255], [50, 0, 0, 127]].concat(), width: 2, height: 1 };
        put_over(&mut picture, 2, &sprite, (-1, 1));
        assert_eq!(picture.as_chunks::<4>().0, [[100, 100, 100, 255], [100, 100, 100, 255], [100, 50, 50, 255], [100, 100, 100, 255]]);
    }

    #[test]
    fn the_player_s_colour_goes_where_the_mask_says() {
        let pixels = vec![[200, 200, 200, 255, 255], [200, 200, 200, 255, 0]];
        let sprite = Sprite { width: 2, height: 1, left: 0.0, top: 0.0, pixels };
        assert_eq!(tinted(&sprite, 0xff_00_00, 0).pixels, [0, 0, 200, 255, 200, 200, 200, 255]);
    }
}
