// The page. It keeps no project of its own: it shows the one of the application, sends commands
// and asks for changes, whoever made them.

const V = document.currentScript?.dataset.v ?? new URL(import.meta.url).searchParams.get("v");
const $ = (s) => document.querySelector(s);
const LANGS = [["en", "English"], ["es", "Español"], ["fr", "Français"]];
const FORMATS = [["YouTube 1080p", 1920, 1080], ["YouTube 4K", 3840, 2160], ["Shorts", 1080, 1920], ["720p", 1280, 720]];
const AUDIO = ".wav,.mp3,.ogg,.m4a,.flac,.aac,.opus";

let lang = Math.max(0, LANGS.findIndex(([k]) => k === (localStorage.lang ?? navigator.language.slice(0, 2))));
const t = (...s) => s[lang];

let meta;            // options, examples and reasons
let state = {};      // last state received
let project = null;
let time = 0;
let playing = false;
let multi = false;
let character = null;
const tab = { left: "script", right: "shot" };
let script = "";     // text being written
let scriptBase = ""; // text of the project when it was last read
let chat = { messages: [], busy: false };
let library = null;

// ------------------------------------------------------------------ small tools

/** Creates an element: h("button.main", {onclick}, "Save"). */
function h(name, props = {}, ...children) {
  const [tag, ...classes] = name.split(".");
  const [kind, id] = tag.split("#");
  const e = document.createElement(kind);
  if (id) e.id = id;
  if (classes.length) e.className = classes.join(" ");
  for (const [k, v] of Object.entries(props)) {
    if (v == null) continue;
    if (k.includes("-") || k === "role" || k === "list") e.setAttribute(k, v);
    else if (k === "style") Object.assign(e.style, v);
    else e[k] = v;
  }
  e.append(...children.flat(3).filter((c) => c != null && c !== false));
  return e;
}

const ICONS = {
  undo: "M6 3 2 7l4 4V8h4a3 3 0 0 1 0 6H6v2h4a5 5 0 0 0 0-10H6z",
  redo: "m10 3 4 4-4 4V8H6a3 3 0 0 0 0 6h4v2H6A5 5 0 0 1 6 6h4z",
  play: "M4 2.5v11l9-5.5z",
  pause: "M3.5 2.5h3v11h-3zm6 0h3v11h-3z",
  start: "M3 2.5h2v11H3zm10 0v11L6 8z",
  close: "m4 3 4 4 4-4 1 1-4 4 4 4-1 1-4-4-4 4-1-1 4-4-4-4z",
  plus: "M7 3h2v4h4v2H9v4H7V9H3V7h4z",
};

function icon(name) {
  const s = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  s.setAttribute("viewBox", "0 0 16 16");
  s.setAttribute("aria-hidden", "true");
  const p = document.createElementNS(s.namespaceURI, "path");
  p.setAttribute("d", ICONS[name]);
  s.append(p);
  return s;
}

const iconButton = (name, label, onclick, props = {}) => h("button.icon.quiet", { type: "button", title: label, "aria-label": label, onclick, ...props }, icon(name));
const button = (text, onclick, kind = "") => h("button" + kind, { type: "button", onclick }, text);

let toastTimer;
function toast(text, bad = false) {
  const e = $("#toast");
  e.textContent = text;
  e.className = bad ? "on bad" : "on";
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (e.className = ""), bad ? 9000 : 4000);
}

// ------------------------------------------------------------------ server

async function api(path, options) {
  const r = await fetch("/api/" + path, options);
  if (r.status === 401) {
    $("#hint").hidden = false;
    $("#hint").textContent = t("Open the link shown by «animatra web».", "Abre el enlace que muestra «animatra web».", "Ouvrez le lien affiché par « animatra web ».");
    throw new Error("key");
  }
  const v = await r.json();
  if ("Err" in v) throw new Error(v.Err);
  return v.Ok;
}

const post = (path, body) => api(path, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });

/** A tool of the application. Requests of the page answer with JSON. */
async function call(tool, args = {}) {
  const r = await post("call", { tool, args });
  return tool.startsWith("__") ? JSON.parse(r[0].text) : r[0]?.text;
}

/** Runs an edit and shows its result; errors go to the user. */
async function edit(tool, args) {
  try {
    const r = await call(tool, args);
    await refresh();
    return r ?? true;
  } catch (e) {
    toast(e.message, true);
    return null;
  }
}

// While a control is dragged only the newest value is sent, and all of it is undone at once.
const pending = new Map();
let gesture = 0;
addEventListener("pointerdown", () => gesture++, true);
addEventListener("focusin", () => gesture++, true);
async function drag(key, tool, args) {
  const waiting = pending.has(key);
  pending.set(key, [tool, args]);
  if (waiting) return;
  while (pending.get(key)) {
    const [tl, a] = pending.get(key);
    pending.set(key, null);
    await edit(tl, { ...a, group: `${key}:${gesture}` });
  }
  pending.delete(key);
}

let refreshing = null;
function refresh() {
  // Requests one after another, so an old answer never replaces a new one.
  refreshing = (refreshing ?? Promise.resolve()).then(read, read);
  return refreshing;
}

async function read() {
  const first = !state.version;
  const s = await call("__state", { version: state.version ?? "" });
  const old = state;
  state = s;
  if (s.project) receive(s.project);
  if (!first && s.change[0] !== old.change[0] && s.change[1]) toast("AI · " + s.change[1]);
  if (!first && s.seek[0] !== old.seek[0]) {
    seek(s.seek[1]);
    if (s.seek[2]) play(true);
  }
  if (!first && s.export?.done && !old.export?.done) toast(t("Video ready", "Video listo", "Vidéo prête"));
  if (s.export?.failed && s.export.failed !== old.export?.failed) toast(s.export.failed, true);
  const bar = (x) => [x.dirty, x.undo, x.redo, x.file, x.export?.progress != null || x.export].map((v) => JSON.stringify(v)).join();
  if (s.project || bar(s) !== bar(old)) renderTop();
  else if (s.export?.progress != null) $("#top progress").value = s.export.progress;
}

function receive(p) {
  project = p;
  if (script === scriptBase) script = p.script;
  scriptBase = p.script;
  time = Math.min(time, duration());
  viewer?.set_project(JSON.stringify(p));
  mix = null;
  if (playing) play(true);
  render();
}

// ------------------------------------------------------------------ project

const shots = () => project.scenes.flatMap((scene) => scene.shots.map((shot) => ({ scene, shot })));
const duration = () => (project ? shots().reduce((a, { shot }) => a + shot.duration, 0) : 0);
const chosen = (shot) => shot.takes.find((k) => k.id === shot.chosen) ?? shot.takes[0];
const person = (id) => project.characters.find((c) => c.id === id);
const name = (group, key) => meta.options[group].find((o) => o.key === key)?.names[lang] ?? key;
const reason = (r) => meta.reasons.find((x) => x[0] === r)?.[lang] ?? r;

/** Shot under the playhead: {scene, shot, start}. */
function current() {
  let start = 0;
  let last = null;
  for (const s of shots()) {
    last = { ...s, start };
    start += s.shot.duration;
    if (time < start - 1e-4) break;
  }
  return last;
}

// ------------------------------------------------------------------ film

let viewer = null;
let mix = null;      // sound of the film: undefined while loading, false if there is none
const player = new Audio();
let clock = 0;

async function loadViewer() {
  const m = await import("/viewer.js?v=" + V);
  await m.default({ module_or_path: "/viewer_bg.wasm?v=" + V });
  if (project) m.set_project(JSON.stringify(project));
  viewer = m;
  m.start("#view");
  layout();
}

/** Places the cameras in the stage. */
let views = "[]";
function layout() {
  const stage = $("#stage").getBoundingClientRect();
  const c = project && current();
  $("#hint").hidden = !!c && !!viewer;
  if (!c) {
    $("#hint").textContent = t("Write a script, or ask your AI assistant for a story.", "Escribe un guion o pide una historia a tu asistente de IA.", "Écrivez un scénario ou demandez une histoire à votre assistant IA.");
  } else if (!viewer) {
    $("#hint").textContent = t("Loading the film…", "Cargando el corto…", "Chargement du film…");
  }
  if (!c || !stage.width) return $("#overlay").replaceChildren();
  const takes = multi ? c.shot.takes.slice(-4) : [chosen(c.shot)];
  const wide = stage.width > stage.height * 1.1;
  const cols = takes.length === 1 ? 1 : takes.length === 2 ? (wide ? 2 : 1) : 2;
  const rows = Math.ceil(takes.length / cols);
  const pad = multi ? 5 : 0;
  const cell = [stage.width / cols, stage.height / rows];
  const aspect = project.width / project.height;
  const list = [];
  const boxes = takes.map((take, i) => {
    const [w0, h0] = [cell[0] - pad * 2, cell[1] - pad * 2];
    const w = Math.floor(Math.min(w0, h0 * aspect));
    const hh = Math.floor(w / aspect);
    const x = Math.round((i % cols) * cell[0] + (cell[0] - w) / 2);
    const y = Math.round(Math.floor(i / cols) * cell[1] + (cell[1] - hh) / 2);
    list.push([[x / stage.width, y / stage.height, w / stage.width, hh / stage.height], multi ? take.id : null]);
    const style = { left: x + "px", top: y + "px", width: w + "px", height: hh + "px" };
    if (!multi) return h("div.view", { style });
    const text = `${name("framing", take.framing)} · ${name("angle", take.angle)}`;
    return h("button.view", { type: "button", style, "aria-pressed": take === chosen(c.shot), "aria-label": text, onclick: () => edit("choose_take", { shot: c.shot.id, take_id: take.id }) }, h("span", {}, text));
  });
  $("#overlay").replaceChildren(...boxes);
  views = JSON.stringify(list);
  viewer?.show(time, views);
}

let shownShot = null;
function seek(v) {
  time = Math.min(Math.max(v, 0), duration());
  if (playing && mix) player.currentTime = time;
  clock = performance.now() - time * 1000;
  moved();
}

/** The time has changed: the film, the playhead and, in another shot, the inspector. */
function moved() {
  const c = project && current();
  if (c?.shot.id !== shownShot) {
    shownShot = c?.shot.id;
    renderSide("right");
    layout();
    document.querySelectorAll(".shot").forEach((e) => e.classList.toggle("now", e.dataset.id === shownShot));
  }
  viewer?.show(time, views);
  head();
}

function head() {
  const total = duration();
  const e = $("#head");
  if (e) e.style.transform = `translateX(${(total ? time / total : 0) * e.parentElement.clientWidth}px)`;
  const f = (s) => `${Math.floor(s / 60)}:${(s % 60).toFixed(1).padStart(4, "0")}`;
  const c = $("#clock");
  if (c) c.replaceChildren(h("b", {}, f(time)), ` / ${f(total)}`);
}

async function play(on) {
  if (!project || !duration()) return;
  if (on && time >= duration() - 0.05) time = 0;
  playing = on;
  if (!on) player.pause();
  const b = $("#play");
  if (b) b.replaceChildren(icon(on ? "pause" : "play"));
  if (!on) return;
  if (mix === null) {
    mix = false;
    if (project.audio.length) {
      try {
        const r = await fetch("/api/mix");
        if (r.ok && r.headers.get("Content-Type") === "audio/wav") {
          URL.revokeObjectURL(player.src);
          player.src = URL.createObjectURL(await r.blob());
          mix = true;
        }
      } catch { /* It plays without sound. */ }
    }
  }
  if (!playing) return;
  if (mix) {
    player.currentTime = time;
    await player.play().catch(() => (mix = false));
  }
  clock = performance.now() - time * 1000;
  cancelAnimationFrame(frame);
  frame = requestAnimationFrame(tick);
}

let frame = 0;
function tick() {
  if (!playing) return;
  time = mix && !player.ended && player.currentTime ? player.currentTime : (performance.now() - clock) / 1000;
  if (time >= duration()) {
    time = duration();
    play(false);
  }
  moved();
  if (playing) frame = requestAnimationFrame(tick);
}

// ------------------------------------------------------------------ drawing the page

const busyTypes = ["text", "number", "range", "color", "textarea"];

/** Redraws a part without disturbing what is being typed or dragged there. */
const late = new Map();
function put(root, make) {
  const a = document.activeElement;
  if (root.contains(a) && busyTypes.includes(a.type)) {
    late.set(root, make);
    return;
  }
  const key = root.contains(a) ? a.dataset.k : null;
  const top = root.scrollTop;
  root.replaceChildren(...[make()].flat(2).filter(Boolean));
  root.scrollTop = top;
  if (key) root.querySelector(`[data-k="${CSS.escape(key)}"]`)?.focus({ preventScroll: true });
}
addEventListener("focusout", () => setTimeout(() => {
  for (const [root, make] of [...late]) {
    late.delete(root);
    put(root, make);
  }
}));

function render() {
  renderTop();
  renderSide("left");
  renderTimeline();
  shownShot = current()?.shot.id;
  renderSide("right");
  layout();
  head();
}

function pick(group, value, onpick, label, k = group) {
  return h("select", { "aria-label": label ?? group, "data-k": k, onchange: (e) => onpick(e.target.value) },
    meta.options[group].map((o) => h("option", { value: o.key, selected: o.key === value, title: o.hint ?? "" }, o.names[lang])));
}

function renderTop() {
  if (!project) return;
  document.title = `${state.dirty ? "• " : ""}${project.title} — Animatra`;
  put($("#top"), () => {
    const ex = state.export;
    const format = FORMATS.findIndex((f) => f[1] === project.width && f[2] === project.height);
    return [
      button(t("Projects", "Proyectos", "Projets"), projectsDialog, ".quiet"),
      h("input#title", { type: "text", value: project.title, "aria-label": t("Title", "Título", "Titre"), oninput: (e) => drag("title", "set_title", { title: e.target.value }) }),
      button(t("Save", "Guardar", "Enregistrer"), save, state.dirty ? "" : ".quiet"),
      h("small#file", {}, state.file ? (state.dirty ? t("Unsaved changes", "Cambios sin guardar", "Modifications non enregistrées") : t("Saved", "Guardado", "Enregistré")) : ""),
      iconButton("undo", t("Undo", "Deshacer", "Annuler"), () => edit("undo", {}), { disabled: !state.undo, "data-k": "undo" }),
      iconButton("redo", t("Redo", "Rehacer", "Rétablir"), () => edit("redo", {}), { disabled: !state.redo, "data-k": "redo" }),
      h("span.grow"),
      pick("style", project.style, (style) => edit("set_style", { style }), t("Style", "Estilo", "Style")),
      h("select", { "aria-label": t("Format", "Formato", "Format"), "data-k": "format", onchange: (e) => edit("set_format", { width: FORMATS[e.target.value][1], height: FORMATS[e.target.value][2], fps: project.fps }) },
        format < 0 && h("option", { selected: true, disabled: true }, `${project.width}×${project.height}`),
        FORMATS.map((f, i) => h("option", { value: i, selected: i === format }, f[0]))),
      h("select", { "aria-label": t("Language", "Idioma", "Langue"), onchange: (e) => setLang(+e.target.value) }, LANGS.map(([, n], i) => h("option", { value: i, selected: i === lang }, n))),
      ex?.progress != null
        ? [h("progress", { value: ex.progress, "aria-label": t("Exporting", "Exportando", "Exportation") }), iconButton("close", t("Cancel", "Cancelar", "Annuler"), () => edit("__cancel_export", {}))]
        : [ex?.done && button(t("Download video", "Descargar video", "Télécharger la vidéo"), () => (location.href = "/api/video")),
          h("button.main", { type: "button", disabled: !duration(), onclick: () => edit("__export", {}) }, t("Export video", "Exportar video", "Exporter la vidéo"))],
    ].flat();
  });
}

function setLang(i) {
  lang = i;
  localStorage.lang = LANGS[i][0];
  document.documentElement.lang = LANGS[i][0];
  library = null;
  document.activeElement?.blur();
  render();
}

const TABS = {
  left: () => [["script", t("Script", "Guion", "Scénario"), scriptPanel], ["characters", t("Characters", "Personajes", "Personnages"), charactersPanel], ["library", t("Library", "Biblioteca", "Bibliothèque"), libraryPanel]],
  right: () => [["shot", t("Shot", "Toma", "Plan"), shotPanel], ["assistant", t("Assistant", "Asistente", "Assistant"), assistantPanel]],
};

function renderSide(side) {
  if (!project) return;
  const all = TABS[side]();
  const choose = (k) => {
    tab[side] = k;
    document.body.dataset.side = side;
    late.delete($(`#${side} .panel`));
    renderSide(side);
  };
  $(`#${side} .tabs`).replaceChildren(...all.map(([k, text]) => h("button", { type: "button", role: "tab", "aria-selected": k === tab[side], onclick: () => choose(k) }, text)));
  put($(`#${side} .panel`), all.find(([k]) => k === tab[side])[2]);
}

// ---- script

function scriptPanel() {
  const update = button(t("Update scenes", "Actualizar escenas", "Mettre à jour les scènes"), send);
  const discard = button(t("Discard", "Descartar", "Abandonner"), () => { script = project.script; area.value = script; changed(); }, ".quiet");
  const example = button(t("Example", "Ejemplo", "Exemple"), () => { script = meta.examples[lang === 1 ? 1 : 0]; area.value = script; changed(); }, ".quiet");
  const area = h("textarea#script", {
    value: script, spellcheck: false, "aria-label": t("Script", "Guion", "Scénario"),
    placeholder: t("INT. KITCHEN - NIGHT\n\nAna (a girl with red hair) walks to Leo.\n\nANA\n(happy)\nI found it!", "INT. COCINA - NOCHE\n\nAna (una niña de pelo rojo) camina hacia Leo.\n\nANA\n(feliz)\n¡Lo encontré!", "INT. CUISINE - NUIT\n\nAna (une fille aux cheveux rouges) marche vers Leo.\n\nANA\n(heureuse)\nJe l'ai trouvé !"),
    oninput: () => { script = area.value; changed(); },
    onkeydown: (e) => { if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) send(); },
  });
  async function send() {
    if (script === project.script) return;
    area.blur();
    if (await edit("write_script", { script })) toast(`${project.scenes.length} ${t("scenes", "escenas", "scènes")}, ${shots().length} ${t("shots", "tomas", "plans")}`);
  }
  function changed() {
    const yes = script !== project.script;
    update.disabled = !yes;
    update.className = yes ? "main" : "";
    discard.hidden = !yes || !project.script;
    example.hidden = !!script;
  }
  changed();
  return [h("div.row", {}, update, discard, example), area];
}

// ---- characters

function charactersPanel() {
  if (!project.characters.length) return h("p.muted", {}, t("Characters are proposed from the script.", "Los personajes se proponen a partir del guion.", "Les personnages sont proposés à partir du scénario."));
  const c = person(character) ?? project.characters[0];
  character = c.id;
  const set = (field, value) => edit("update_character", { character: c.id, design: { [field]: value } });
  const slide = (field, value) => drag(c.id + field, "update_character", { character: c.id, design: { [field]: value } });
  const choice = (text, group) => [h("span", {}, text), pick(group, c.design[group], (v) => set(group, v), text)];
  const size = (text, field, min, max) => [h("span", {}, text), h("input", { type: "range", min, max, step: 0.01, value: c.design[field], "aria-label": text, oninput: (e) => slide(field, +e.target.value) })];
  const color = (text, field) => h("label", {}, h("input", { type: "color", value: c.design[field], oninput: (e) => slide(field, e.target.value) }), text);
  return h("div.stack", {},
    h("div.chips", {}, project.characters.map((x) => h("button", { type: "button", "aria-pressed": x.id === c.id, "data-k": x.id, onclick: () => { character = x.id; renderSide("left"); } }, (x.approved ? "✓ " : "") + x.name))),
    !c.approved && h("div.notice", {}, t("Proposal", "Propuesta", "Proposition"), button(t("Approve", "Aprobar", "Approuver"), () => edit("update_character", { character: c.id, approved: true }))),
    c.notes && h("p.muted", {}, c.notes),
    h("div.fields", {},
      choice(t("Species", "Especie", "Espèce"), "species"),
      size(t("Height", "Estatura", "Taille"), "height", 0.5, 1.4),
      size(t("Build", "Complexión", "Carrure"), "build", 0.6, 1.6),
      size(t("Head", "Cabeza", "Tête"), "head", 0.7, 1.6),
      choice(t("Hair", "Pelo", "Cheveux"), "hair"),
      choice(t("Outfit", "Ropa", "Tenue"), "outfit"),
      choice(t("Accessory", "Accesorio", "Accessoire"), "accessory")),
    h("div.colors", {},
      color(t("Skin", "Piel", "Peau"), "skin"), color(t("Hair", "Pelo", "Cheveux"), "hair_color"),
      color(t("Eyes", "Ojos", "Yeux"), "eye_color"), color(t("Top", "Arriba", "Haut"), "top_color"),
      color(t("Bottom", "Abajo", "Bas"), "bottom_color"), color(t("Shoes", "Zapatos", "Chaussures"), "shoe_color"),
      color(t("Accessory", "Accesorio", "Accessoire"), "accessory_color")),
    button(t("Save to my library", "Guardar en mi biblioteca", "Enregistrer dans ma bibliothèque"), async () => {
      if (await edit("library_save", { character: c.id })) toast(c.name + " ✓");
      library = null;
    }));
}

// ---- library

function libraryPanel() {
  if (!library) {
    call("library_list").then((r) => { library = r.startsWith("[") ? JSON.parse(r) : []; if (tab.left === "library") renderSide("left"); }, (e) => toast(e.message, true));
    return h("p.muted", {}, "…");
  }
  if (!library.length) return h("p.muted", {}, t("Save here the characters you want to use in other films.", "Guarda aquí los personajes que quieras usar en otros cortos.", "Enregistrez ici les personnages à réutiliser dans d'autres films."));
  const target = person(character);
  return library.map((c) => h("div.person", {},
    h("span.swatch", {}, ["hair_color", "skin", "top_color"].map((k) => h("i", { style: { background: c.design[k] } }))),
    h("span.grow", {}, c.name),
    button(t("Add", "Agregar", "Ajouter"), () => edit("library_use", { id: c.id })),
    target && h("button.quiet", { type: "button", title: t("Give this look to the character", "Dar este aspecto al personaje", "Donner cette apparence au personnage"), onclick: () => edit("library_use", { id: c.id, replace: target.id }) }, "→ " + target.name)));
}

// ---- shot

function shotPanel() {
  const c = current();
  if (!c) return h("p.muted", {}, t("Write a script to get the first shots.", "Escribe un guion para obtener las primeras tomas.", "Écrivez un scénario pour obtenir les premiers plans."));
  const { scene, shot } = c;
  const id = shot.id;
  const now = chosen(shot);
  const number = (value, oninput, props = {}) => h("input", { type: "number", value: +value.toFixed(2), step: 0.1, oninput: (e) => { if (e.target.value !== "" && e.target.checkValidity()) oninput(+e.target.value); }, ...props });

  const acting = scene.actors.map((a) => {
    const m = shot.moves.find((x) => x.character === a.character);
    const clip = m?.clip ?? "idle";
    const moves = clip === "walk" || clip === "run";
    const go = (to) => ({ shot: id, character: a.character, clip, ...(to && { to }) });
    return [
      h("span", {}, person(a.character)?.name ?? a.character),
      h("div.row.place", {},
        pick("clip", clip, (v) => edit("set_action", { ...go(["walk", "run"].includes(v) ? m?.to : null), clip: v }), null, "clip" + a.character),
        m?.to
          ? [0, 1].map((i) => number(m.to[i], (v) => drag(id + a.character + i, "set_action", go(m.to.map((x, j) => (j === i ? (m.to[j] = v) : x)))), { min: -8, max: 8, title: "xz"[i] + " (m)", "aria-label": "xz"[i] }))
          : moves && h("button", { type: "button", title: t("Choose where", "Elegir a dónde", "Choisir où"), onclick: () => edit("set_action", go([a.x + 1, a.z])) }, "→")),
    ];
  });

  const takes = shot.takes.map((k) => {
    const on = k === now;
    const change = (changes) => edit("update_take", { shot: id, take_id: k.id, changes: { ...changes, reason: "", author: "user" } });
    const by = { ai: "AI", user: t("you", "tú", "vous"), rules: "auto" }[k.author];
    return h("div.take", {},
      h("label", {}, h("input", { type: "radio", name: "take", checked: on, "data-k": k.id, onchange: () => edit("choose_take", { shot: id, take_id: k.id }) }),
        `${name("framing", k.framing)} · ${name("movement", k.movement)}`, h("small", {}, by)),
      k.reason && h("p.muted", {}, reason(k.reason)),
      on && h("div.pair", {}, ["framing", "angle", "relation", "movement"].map((g) => pick(g, k[g], (v) => change({ [g]: v })))),
      on && h("div.row", {},
        h("div.chips.grow", {}, scene.actors.map((a) => h("button", { type: "button", "aria-pressed": (k.subject ?? shot.character) === a.character, onclick: () => change({ subject: a.character }) }, person(a.character)?.name ?? a.character))),
        shot.takes.length > 1 && iconButton("close", t("Delete this camera", "Borrar esta cámara", "Supprimer cette caméra"), () => edit("remove_take", { shot: id, take_id: k.id }))));
  });

  const sounds = project.audio.filter((a) => !a.shot || a.shot === id).map((a) => h("div.row", {},
    h("span.grow", { title: a.path, style: { overflow: "hidden", textOverflow: "ellipsis" } }, a.path.split(/[\\/]/).pop()),
    number(a.gain, (gain) => drag("gain" + a.id, "update_audio", { audio: a.id, gain }), { min: 0, max: 4, step: 0.05, title: t("Volume", "Volumen", "Volume"), "aria-label": t("Volume", "Volumen", "Volume") }),
    iconButton("close", t("Remove", "Quitar", "Retirer"), () => edit("remove_audio", { audio: a.id }))));

  return h("div.stack", {},
    h("h3", {}, scene.heading),
    h("div.pair", {}, pick("place", scene.place, (place) => edit("set_scene", { scene: scene.id, place })), pick("time", scene.time, (v) => edit("set_scene", { scene: scene.id, time: v }))),
    h("div", {}, shot.kind === "dialogue" && h("div.who", {}, person(shot.character)?.name), h("p.line", {}, shot.text)),
    h("div.row", {},
      number(shot.duration, (d) => drag("duration" + id, "update_shot", { shot: id, duration: d }), { min: 0.2, max: 120, "aria-label": t("Seconds", "Segundos", "Secondes") }), "s",
      pick("emotion", shot.emotion, (emotion) => edit("update_shot", { shot: id, emotion }), t("Emotion", "Emoción", "Émotion"))),
    acting.length && [h("h3", {}, t("Action", "Acción", "Action")), h("div.fields", {}, acting)],
    h("div.row", {}, h("h3.grow", {}, t("Cameras", "Cámaras", "Caméras")),
      h("label.row", {}, h("input", { type: "checkbox", checked: multi, "data-k": "multi", onchange: (e) => { multi = e.target.checked; layout(); } }), t("See all", "Ver todas", "Tout voir")),
      iconButton("plus", t("Add a camera", "Agregar una cámara", "Ajouter une caméra"), () => {
        const { framing, angle, relation, movement, subject } = now;
        edit("add_take", { shot: id, framing, angle, relation, movement, ...(subject && { subject }), choose: true, author: "user" });
      })),
    takes,
    h("h3", {}, t("Sound", "Sonido", "Son")),
    sounds,
    h("div.row.wrap", {},
      button(t("Add a voice", "Agregar voz", "Ajouter une voix"), () => upload(id, 1)),
      button(t("Add music", "Agregar música", "Ajouter une musique"), () => upload(null, 0.25))));
}

function upload(shot, gain) {
  h("input", { type: "file", accept: AUDIO, onchange: async (e) => {
    const f = e.target.files[0];
    if (!f) return;
    toast(t("Uploading…", "Subiendo…", "Envoi…"));
    try {
      const path = await api("audio?name=" + encodeURIComponent(f.name), { method: "POST", body: f });
      if (await edit("add_audio", { path, gain, ...(shot && { shot }) })) toast(f.name + " ✓");
    } catch (err) {
      toast(err.message, true);
    }
  } }).click();
}

// ---- assistant

function assistantPanel() {
  const connect = button(t("Connect AI", "Conectar IA", "Connecter une IA"), connectDialog);
  if (!meta.chat) return h("div.stack", {}, h("p.muted", {}, t("This chat uses Claude Code, which is not installed on the computer that runs Animatra. You can connect another assistant and talk to it in its own window.", "Este chat usa Claude Code, que no está instalado en el equipo donde corre Animatra. Puedes conectar otro asistente y hablar con él en su propia ventana.", "Cette discussion utilise Claude Code, qui n'est pas installé sur l'ordinateur où tourne Animatra. Vous pouvez connecter un autre assistant et lui parler dans sa fenêtre.")), connect);
  const talk = h("div#talk", { "aria-live": "polite" },
    !chat.messages.length && h("div.stack", {}, h("small", {}, t("Ask for a story, a change of camera or a new look. It uses your own Claude Code account.", "Pide una historia, un cambio de cámara o un nuevo aspecto. Usa tu propia cuenta de Claude Code.", "Demandez une histoire, un changement de caméra ou une nouvelle apparence. Votre compte Claude Code est utilisé.")), connect),
    chat.messages.map(([who, text]) => h("p." + who, {}, text)),
    chat.busy && h("p.busy", {}, t("Working on the film…", "Trabajando en el corto…", "Au travail sur le film…")));
  const area = h("textarea", { rows: 2, value: assistantPanel.draft ?? "", "aria-label": t("Message", "Mensaje", "Message"), oninput: () => (assistantPanel.draft = area.value),
    onkeydown: (e) => { if (e.key === "Enter" && !e.shiftKey && !e.isComposing) { e.preventDefault(); send(); } } });
  async function send() {
    const text = area.value.trim();
    if (!text || chat.busy) return;
    assistantPanel.draft = area.value = "";
    area.blur();
    try {
      chat = await post("chat", { text });
      follow();
    } catch (e) {
      toast(e.message, true);
    }
    renderSide("right");
  }
  requestAnimationFrame(() => (talk.scrollTop = talk.scrollHeight));
  return [talk, h("div.row", {}, area, h("button.main", { type: "button", disabled: chat.busy, onclick: send }, t("Send", "Enviar", "Envoyer")))];
}

let following = false;
async function follow() {
  if (following) return;
  following = true;
  while (chat.busy) {
    await new Promise((r) => setTimeout(r, 900));
    chat = await api("chat").catch(() => chat);
  }
  following = false;
  if (tab.right === "assistant") renderSide("right");
}

// ---- timeline

function renderTimeline() {
  const total = duration();
  const track = h("div#track", { role: "slider", tabIndex: 0, "aria-label": t("Timeline", "Línea de tiempo", "Ligne de temps"), "aria-valuemin": 0, "aria-valuemax": total.toFixed(1), "aria-valuenow": time.toFixed(1) },
    project.scenes.filter((s) => s.shots.length).map((s) => h("div.scene", { style: { flex: `${s.shots.reduce((a, x) => a + x.duration, 0)} 1 0` } }, h("span", {}, s.heading),
      s.shots.map((x) => h("div.shot" + (x.kind === "dialogue" ? ".speech" : "") + (project.audio.some((a) => a.shot === x.id) ? ".sound" : "") + (x.id === current().shot.id ? ".now" : ""),
        { "data-id": x.id, title: x.text, style: { flex: `${x.duration} 1 0` } }, x.text, h("small", {}, name("framing", chosen(x).framing)))))),
    h("div#head"));
  const go = (e) => {
    const r = track.getBoundingClientRect();
    seek(((e.clientX - r.left) / r.width) * duration());
  };
  track.onpointerdown = (e) => { track.setPointerCapture(e.pointerId); go(e); };
  track.onpointermove = (e) => { if (track.hasPointerCapture(e.pointerId)) go(e); };
  put($("#timeline"), () => [
    h("div.row", {}, iconButton("start", t("Start", "Inicio", "Début"), () => seek(0)),
      h("button#play.main.icon", { type: "button", disabled: !total, "data-k": "play", title: t("Play (space)", "Reproducir (espacio)", "Lire (espace)"), "aria-label": t("Play", "Reproducir", "Lire"), onclick: () => play(!playing) }, icon(playing ? "pause" : "play")),
      h("span#clock")),
    total > 0 && track]);
}

// ---- dialogs

function dialog(...content) {
  const d = $("#dialog");
  d.replaceChildren(h("div.stack", {}, content));
  if (!d.open) d.showModal();
  return d;
}
const closeDialog = () => $("#dialog").close();
const cancel = () => button(t("Cancel", "Cancelar", "Annuler"), closeDialog, ".quiet");

async function save() {
  try {
    await call("__save");
    toast(t("Saved", "Guardado", "Enregistré"));
    await refresh();
    return true;
  } catch (e) {
    if (e.message !== "name") return toast(e.message, true);
  }
  return new Promise((done) => {
    const field = h("input", { type: "text", value: project.title, "aria-label": t("Name", "Nombre", "Nom") });
    const go = async (replace) => {
      try {
        await call("__save", { name: field.value, replace });
        closeDialog();
        toast(t("Saved", "Guardado", "Enregistré"));
        await refresh();
        done(true);
      } catch (e) {
        if (e.message !== "exists") return toast(e.message, true);
        d.querySelector(".row.end").replaceChildren(h("span.grow", {}, t("That name already exists.", "Ese nombre ya existe.", "Ce nom existe déjà.")), cancel(), button(t("Replace", "Reemplazar", "Remplacer"), () => go(true), ".main"));
      }
    };
    const d = dialog(h("h2", {}, t("Save the project", "Guardar el proyecto", "Enregistrer le projet")), field, h("div.row.end", {}, cancel(), button(t("Save", "Guardar", "Enregistrer"), () => go(false), ".main")));
    field.onkeydown = (e) => { if (e.key === "Enter") go(false); };
    d.addEventListener("close", () => done(false), { once: true });
    field.select();
  });
}

/** Opens or creates a project; asks first if there is unsaved work. */
async function leave(tool, args) {
  try {
    await call(tool, args);
    closeDialog();
    play(false);
    time = 0;
    script = scriptBase;
    await refresh();
  } catch (e) {
    if (e.message !== "unsaved") return toast(e.message, true);
    dialog(h("h2", {}, t("There are unsaved changes", "Hay cambios sin guardar", "Des modifications ne sont pas enregistrées")),
      h("div.row.end", {}, cancel(), button(t("Discard them", "Descartarlos", "Les abandonner"), () => leave(tool, { ...args, discard: true })),
        button(t("Save", "Guardar", "Enregistrer"), async () => { if (await save()) leave(tool, args); }, ".main")));
  }
}

async function projectsDialog() {
  const list = await call("__projects").catch((e) => (toast(e.message, true), []));
  dialog(h("h2", {}, t("Projects", "Proyectos", "Projets")),
    list.length ? h("div.list", {}, list.map((p) => button(p.name, () => leave("__open", { path: p.path })))) : h("p.muted", {}, t("No saved projects yet.", "Todavía no hay proyectos guardados.", "Aucun projet enregistré.")),
    h("div.row.end", {}, cancel(), button(t("New project", "Proyecto nuevo", "Nouveau projet"), () => leave("__new", { title: t("Untitled", "Sin título", "Sans titre") }), ".main")));
}

async function connectDialog() {
  const list = await api("assistants").catch((e) => (toast(e.message, true), []));
  list.sort((a, b) => b.found - a.found);
  dialog(h("h2", {}, t("Connect an AI assistant", "Conectar un asistente de IA", "Connecter un assistant IA")),
    h("p.muted", {}, t("These are the assistants on the computer that runs Animatra. They edit this same project; you see every change and can undo it.", "Estos son los asistentes del equipo donde corre Animatra. Editan este mismo proyecto; ves cada cambio y puedes deshacerlo.", "Voici les assistants de l'ordinateur où tourne Animatra. Ils modifient ce même projet ; vous voyez chaque changement et pouvez l'annuler.")),
    h("div.list", {}, list.map((a) => {
      const b = h("button", { type: "button", disabled: !a.found }, a.found ? t("Connect", "Conectar", "Connecter") : t("Not found", "No encontrado", "Introuvable"));
      b.onclick = async () => {
        b.disabled = true;
        try { await post("connect", { id: a.id }); b.textContent = "✓"; } catch (e) { b.disabled = false; toast(e.message, true); }
      };
      return h("div", {}, a.name, b);
    })),
    h("div.row.end", {}, button(t("Close", "Cerrar", "Fermer"), closeDialog)));
}

// ------------------------------------------------------------------ start

addEventListener("keydown", (e) => {
  const mod = e.ctrlKey || e.metaKey;
  if (mod && e.key.toLowerCase() === "s") {
    e.preventDefault();
    return save();
  }
  if (e.target.matches("input:not([type=radio], [type=checkbox]), textarea, select") || $("#dialog").open) return;
  if (mod && e.key.toLowerCase() === "z") edit(e.shiftKey ? "redo" : "undo", {});
  else if (mod && e.key.toLowerCase() === "y") edit("redo", {});
  else if (e.key === " " && !e.target.matches("button")) play(!playing);
  else if (e.key === "ArrowRight" || e.key === "ArrowLeft") seek(time + (e.key === "ArrowRight" ? 1 : -1) / (project?.fps ?? 24));
  else return;
  e.preventDefault();
});

document.documentElement.lang = LANGS[lang][0];
new ResizeObserver(() => { layout(); head(); }).observe($("#stage"));
meta = await api("options");
chat = await api("chat");
if (chat.busy) follow();
await refresh();
loadViewer().catch((e) => {
  $("#hint").hidden = false;
  $("#hint").textContent = t("This browser could not start the 3D view: ", "Este navegador no pudo iniciar la vista 3D: ", "Ce navigateur n'a pas pu démarrer la vue 3D : ") + e.message;
});
// Changes made by the assistant or in another window. A hidden page asks less often.
let lost = false;
for (;;) {
  await new Promise((r) => setTimeout(r, document.hidden ? 5000 : 600));
  try {
    await refresh();
    if (lost) toast(t("Connected again", "Conexión recuperada", "Connexion rétablie"));
    lost = false;
  } catch {
    if (!lost) toast(t("Connection lost; trying again…", "Conexión perdida; reintentando…", "Connexion perdue ; nouvel essai…"), true);
    lost = true;
  }
}
