"""Packs the flags of assets/flags/*.png into assets/flags/flags.bin, which goes in the executable.

Usage: python scripts/make-flags.py

Each file is called by the two-letter code of its country (pl.png). Flags are 40 pixels wide; wider ones are
reduced. The file: the magic BOFL, the count (u16), then for each flag its three-letter code and its height (u8), then
the deflated pixels, BGRA, flag after flag. Only Python's own library is needed.
"""

import pathlib
import struct
import zlib

WIDTH = 40
FOLDER = pathlib.Path(__file__).parent.parent / "assets" / "flags"

# Two-letter and three-letter codes of the countries (ISO 3166-1; XK is Kosovo's usual one).
CODES = dict(pair.split(":") for pair in """
    AD:AND AE:ARE AF:AFG AG:ATG AI:AIA AL:ALB AM:ARM AO:AGO AQ:ATA AR:ARG AS:ASM AT:AUT AU:AUS AW:ABW AX:ALA AZ:AZE
    BA:BIH BB:BRB BD:BGD BE:BEL BF:BFA BG:BGR BH:BHR BI:BDI BJ:BEN BL:BLM BM:BMU BN:BRN BO:BOL BQ:BES BR:BRA BS:BHS
    BT:BTN BV:BVT BW:BWA BY:BLR BZ:BLZ CA:CAN CC:CCK CD:COD CF:CAF CG:COG CH:CHE CI:CIV CK:COK CL:CHL CM:CMR CN:CHN
    CO:COL CR:CRI CU:CUB CV:CPV CW:CUW CX:CXR CY:CYP CZ:CZE DE:DEU DJ:DJI DK:DNK DM:DMA DO:DOM DZ:DZA EC:ECU EE:EST
    EG:EGY EH:ESH ER:ERI ES:ESP ET:ETH FI:FIN FJ:FJI FK:FLK FM:FSM FO:FRO FR:FRA GA:GAB GB:GBR GD:GRD GE:GEO GF:GUF
    GG:GGY GH:GHA GI:GIB GL:GRL GM:GMB GN:GIN GP:GLP GQ:GNQ GR:GRC GS:SGS GT:GTM GU:GUM GW:GNB GY:GUY HK:HKG HM:HMD
    HN:HND HR:HRV HT:HTI HU:HUN ID:IDN IE:IRL IL:ISR IM:IMN IN:IND IO:IOT IQ:IRQ IR:IRN IS:ISL IT:ITA JE:JEY JM:JAM
    JO:JOR JP:JPN KE:KEN KG:KGZ KH:KHM KI:KIR KM:COM KN:KNA KP:PRK KR:KOR KW:KWT KY:CYM KZ:KAZ LA:LAO LB:LBN LC:LCA
    LI:LIE LK:LKA LR:LBR LS:LSO LT:LTU LU:LUX LV:LVA LY:LBY MA:MAR MC:MCO MD:MDA ME:MNE MF:MAF MG:MDG MH:MHL MK:MKD
    ML:MLI MM:MMR MN:MNG MO:MAC MP:MNP MQ:MTQ MR:MRT MS:MSR MT:MLT MU:MUS MV:MDV MW:MWI MX:MEX MY:MYS MZ:MOZ NA:NAM
    NC:NCL NE:NER NF:NFK NG:NGA NI:NIC NL:NLD NO:NOR NP:NPL NR:NRU NU:NIU NZ:NZL OM:OMN PA:PAN PE:PER PF:PYF PG:PNG
    PH:PHL PK:PAK PL:POL PM:SPM PN:PCN PR:PRI PS:PSE PT:PRT PW:PLW PY:PRY QA:QAT RE:REU RO:ROU RS:SRB RU:RUS RW:RWA
    SA:SAU SB:SLB SC:SYC SD:SDN SE:SWE SG:SGP SH:SHN SI:SVN SJ:SJM SK:SVK SL:SLE SM:SMR SN:SEN SO:SOM SR:SUR SS:SSD
    ST:STP SV:SLV SX:SXM SY:SYR SZ:SWZ TC:TCA TD:TCD TF:ATF TG:TGO TH:THA TJ:TJK TK:TKL TL:TLS TM:TKM TN:TUN TO:TON
    TR:TUR TT:TTO TV:TUV TW:TWN TZ:TZA UA:UKR UG:UGA UM:UMI US:USA UY:URY UZ:UZB VA:VAT VC:VCT VE:VEN VG:VGB VI:VIR
    VN:VNM VU:VUT WF:WLF WS:WSM XK:XKK YE:YEM YT:MYT ZA:ZAF ZM:ZMB ZW:ZWE
""".split())


def read_png(path):
    """Width, height and rows of RGBA pixels of a PNG that is not interlaced."""
    data, at = path.read_bytes(), 8
    packed, palette, clear = b"", b"", b""
    while at < len(data):
        size, kind = struct.unpack(">I4s", data[at : at + 8])
        body = data[at + 8 : at + 8 + size]
        at += size + 12
        if kind == b"IHDR":
            width, height, depth, color, _, _, interlaced = struct.unpack(">IIBBBBB", body)
        elif kind == b"PLTE":
            palette = body
        elif kind == b"tRNS":
            clear = body
        elif kind == b"IDAT":
            packed += body
    if interlaced or depth == 16:
        raise ValueError(f"{path}: this kind of PNG is not read")
    channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[color]
    raw = zlib.decompress(packed)
    stride, step = (width * channels * depth + 7) // 8, max(1, channels * depth // 8)
    rows, before = [], bytearray(stride)
    for y in range(height):
        start = y * (stride + 1)
        way, line = raw[start], bytearray(raw[start + 1 : start + 1 + stride])
        for i in range(stride):
            left = line[i - step] if i >= step else 0
            up, corner = before[i], before[i - step] if i >= step else 0
            if way == 1:
                line[i] = (line[i] + left) & 255
            elif way == 2:
                line[i] = (line[i] + up) & 255
            elif way == 3:
                line[i] = (line[i] + (left + up) // 2) & 255
            elif way == 4:
                guess = left + up - corner
                near = min((left, up, corner), key=lambda v: abs(guess - v))
                line[i] = (line[i] + near) & 255
        before = line
        samples = [(line[k * depth // 8] >> (8 - depth - k * depth % 8)) & (2**depth - 1) for k in range(width * channels)]
        rows.append([pixel(samples[x * channels : (x + 1) * channels], color, depth, palette, clear) for x in range(width)])
    return width, height, rows


def pixel(samples, color, depth, palette, clear):
    if color == 3:
        i = samples[0]
        return (*palette[i * 3 : i * 3 + 3], clear[i] if i < len(clear) else 255)
    if color in (0, 4):
        grey = samples[0] * 255 // (2**depth - 1)
        return (grey, grey, grey, samples[1] if color == 4 else 255)
    return (*samples[:3], samples[3] if color == 6 else 255)


def reduced(width, height, rows):
    """The rows at the width of the rest, each pixel the mean of those it covers."""
    by = width // WIDTH
    if width % WIDTH:
        raise ValueError(f"a flag {width} pixels wide")
    out = []
    for y in range(height // by):
        block = lambda x: [rows[y * by + j][x * by + i] for j in range(by) for i in range(by)]
        out.append([tuple(sum(c) // len(c) for c in zip(*block(x))) for x in range(WIDTH)])
    return out


def main():
    index, pixels = b"", b""
    files = sorted(FOLDER.glob("*.png"), key=lambda p: CODES[p.stem.upper()])
    for path in files:
        rows = reduced(*read_png(path))
        index += CODES[path.stem.upper()].encode() + bytes([len(rows)])
        for red, green, blue, alpha in (p for row in rows for p in row):
            pixels += bytes(c * alpha // 255 for c in (blue, green, red)) + bytes([alpha])
    out = FOLDER / "flags.bin"
    out.write_bytes(b"BOFL" + struct.pack("<H", len(files)) + index + zlib.compress(pixels, 9)[2:-4])
    print(f"{out}: {len(files)} flags, {out.stat().st_size} bytes")


if __name__ == "__main__":
    main()
