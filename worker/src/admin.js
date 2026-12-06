// The owner's page to create, suspend and revoke keys. It asks for the
// admin password (ADMIN_TOKEN) and keeps it only for the browser tab.

export const ADMIN_PAGE = `<!doctype html>
<html lang="es">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Claves · Build Order Studio</title>
<style>
  body { font: 15px/1.5 system-ui, sans-serif; max-width: 860px; margin: 2rem auto; padding: 0 1rem; color: #1d2329; }
  h1 { font-size: 1.4rem; margin-bottom: .2rem; }
  p.lead { color: #5b6670; margin-top: 0; }
  form, .box { display: flex; gap: .5rem; margin: 1rem 0; flex-wrap: wrap; }
  input { padding: .45rem .6rem; border: 1px solid #c4ccd3; border-radius: 6px; font: inherit; min-width: 16rem; }
  button { padding: .45rem .8rem; border: 0; border-radius: 6px; background: #2457c5; color: #fff; font: inherit; cursor: pointer; }
  button.quiet { background: #e8ecef; color: #1d2329; }
  table { width: 100%; border-collapse: collapse; margin-top: 1rem; }
  th, td { text-align: left; padding: .45rem .4rem; border-bottom: 1px solid #e3e7ea; }
  .new { background: #eef6ee; border: 1px solid #b9dcb9; border-radius: 8px; padding: .8rem 1rem; display: none; }
  .new code { font-size: 1.1rem; user-select: all; }
  .err { color: #b3261e; }
</style>
</head>
<body>
<h1>Claves de colaboración</h1>
<p class="lead">Cada clave deja proponer a Build Order Base sin cuenta de GitHub. La propuesta llega como pull request a nombre del colaborador.</p>

<div class="box" id="login">
  <input id="token" type="password" placeholder="Contraseña de administración" autocomplete="current-password">
  <button id="enter">Entrar</button>
</div>

<div id="main" hidden>
  <form id="create">
    <input id="name" placeholder="Nombre que se acreditará" maxlength="60" required>
    <button>Crear clave</button>
  </form>
  <div class="new" id="new">Clave para <b id="newname"></b>: <code id="newkey"></code><br>
    Cópiala ahora y dásela al colaborador: no se vuelve a mostrar.</div>
  <p class="err" id="err"></p>
  <table>
    <thead><tr><th>Nombre</th><th>Estado</th><th>Creada</th><th>Último uso</th><th>Propuestas</th><th></th></tr></thead>
    <tbody id="rows"></tbody>
  </table>
</div>

<script>
const $ = (id) => document.getElementById(id);
const STATES = { active: "activa", suspended: "suspendida", revoked: "revocada" };
let token = sessionStorage.getItem("admin") || "";

async function call(method, path, body) {
  const r = await fetch("/admin/api" + path, {
    method,
    headers: { authorization: "Bearer " + token, "content-type": "application/json" },
    body: body ? JSON.stringify(body) : undefined,
  });
  const data = await r.json();
  if (!r.ok) throw new Error(data.error || r.status);
  return data;
}

function cell(text) {
  const td = document.createElement("td");
  td.textContent = text;
  return td;
}

async function load() {
  $("err").textContent = "";
  try {
    const { keys } = await call("GET", "/keys");
    $("login").hidden = true;
    $("main").hidden = false;
    const rows = $("rows");
    rows.replaceChildren();
    for (const k of keys.sort((a, b) => a.name.localeCompare(b.name))) {
      const tr = document.createElement("tr");
      tr.append(cell(k.name), cell(STATES[k.status] || k.status), cell(k.created), cell(k.last), cell(String(k.sent)));
      const actions = document.createElement("td");
      const act = (label, what, quiet) => {
        const b = document.createElement("button");
        b.textContent = label;
        if (quiet) b.className = "quiet";
        b.onclick = async () => {
          if (what === "revoke" && !confirm("¿Revocar la clave de " + k.name + "? No se puede deshacer.")) return;
          try { await call("POST", "/keys/" + k.id + "/" + what); load(); } catch (e) { $("err").textContent = e.message; }
        };
        actions.append(b, " ");
      };
      if (k.status === "active") act("Suspender", "suspend", true);
      if (k.status === "suspended") act("Reactivar", "activate", true);
      if (k.status !== "revoked") act("Revocar", "revoke");
      tr.append(actions);
      rows.append(tr);
    }
  } catch (e) {
    $("login").hidden = false;
    $("main").hidden = true;
    if (token) $("err").textContent = e.message;
  }
}

$("enter").onclick = () => { token = $("token").value; sessionStorage.setItem("admin", token); load(); };
$("create").onsubmit = async (ev) => {
  ev.preventDefault();
  try {
    const { key } = await call("POST", "/keys", { name: $("name").value });
    $("newname").textContent = $("name").value;
    $("newkey").textContent = key + "@" + location.host;
    $("new").style.display = "block";
    $("name").value = "";
    load();
  } catch (e) { $("err").textContent = e.message; }
};
if (token) load();
</script>
</body>
</html>`;
