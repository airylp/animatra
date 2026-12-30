// The page. It keeps no project of its own: it shows the one of the application, sends commands
// and asks for changes, whoever made them.

const V = document.currentScript?.dataset.v ?? new URL(import.meta.url).searchParams.get("v");
const $ = (s) => document.querySelector(s);
const LANGS = [["en", "English"], ["es", "Español"], ["fr", "Français"]];
const FORMATS = [["YouTube", 1920, 1080], ["YouTube 4K", 3840, 2160], ["Shorts", 1080, 1920], ["720p", 1280, 720]];
const FPS = [12, 24, 30, 60];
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
const SECTIONS = ["project", "edit", "characters"];
let section = SECTIONS.includes(localStorage.section) ? localStorage.section : "project";
const tab = { edit: { left: "script", right: "shot" }, characters: { left: "cast", right: "look" } };
const pose = { emotion: "neutral", clip: "idle" }; // what the character does in its section
let projects = null; // saved projects; null until they are read
let disk = null;     // what the project takes on disk
const folded = new Set(); // folders closed in that list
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
    go("edit");
    seek(s.seek[1]);
    if (s.seek[2]) play(true);
  }
  if (!first && s.export?.done && !old.export?.done) toast(t("Video ready", "Video listo", "Vidéo prête"));
  if (s.export?.failed && s.export.failed !== old.export?.failed) toast(s.export.failed, true);
  const bar = (x) => [x.dirty, x.undo, x.redo, x.file, x.export?.progress != null || x.export, x.voices].map((v) => JSON.stringify(v)).join();
  if (s.project || bar(s) !== bar(old)) {
    renderTop();
    if (section === "project") { renderHome(); measure(); }
    if (section === "characters" && JSON.stringify(s.voices) !== JSON.stringify(old.voices)) renderSide("right");
  }
  else if (s.export?.progress != null) {
    $("#top progress").value = s.export.progress;
    if (section === "project") measure(5000);
  }
}

function receive(p) {
  project = p;
  if (script === scriptBase) script = p.script;
  scriptBase = p.script;
  time = Math.min(time, duration());
  feed();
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
  viewer = m;
  feed();
  m.start("#view");
  layout();
}

/** Gives the viewer what it draws: the film or, in the section of characters, one of them alone. */
let portrait = null; // project with a single shot, made only to look at a character
function feed() {
  portrait = null;
  if (!project || !viewer) return;
  const c = section === "characters" && selected();
  if (c) {
    const take = (id, framing) => ({ id, framing, angle: "eye_level", relation: "single", movement: "fixed" });
    const shot = { id: "portrait", duration: 4, kind: "action", character: c.id, text: "", emotion: pose.emotion, moves: [{ character: c.id, clip: pose.clip }], takes: [take("full", "full"), take("face", "close_up")], chosen: "full" };
    portrait = { ...project, width: 1000, height: 1000, characters: [c], audio: [], scenes: [{ id: "portrait", heading: "", place: "park", time: "day", actors: [{ character: c.id, x: 0, z: 0, facing: 0 }], shots: [shot] }] };
  }
  viewer.set_project(JSON.stringify(portrait ?? project));
}

/** The full body and the face, side by side or one above the other. */
function layoutPortrait() {
  const stage = $("#stage").getBoundingClientRect();
  const c = selected();
  $("#hint").hidden = !!c && !!viewer;
  $("#hint").textContent = c ? t("Loading…", "Cargando…", "Chargement…") : t("Characters are proposed from the script. You can also add them here.", "Los personajes se proponen a partir del guion. También puedes agregarlos aquí.", "Les personnages sont proposés à partir du scénario. Vous pouvez aussi en ajouter ici.");
  $("#overlay").replaceChildren();
  const high = stage.height - (c ? $("#pose").offsetHeight : 0);
  if (!c || !stage.width || high < 20) return;
  const side = Math.min((stage.width - 15) / 2, high - 10);
  const [x, y] = [(stage.width - side * 2 - 5) / 2, (high - side) / 2];
  views = JSON.stringify(["full", "face"].map((id, i) => [[(x + i * (side + 5)) / stage.width, y / stage.height, side / stage.width, side / stage.height], id]));
  animate();
}

let posing = 0;
function animate() {
  cancelAnimationFrame(posing);
  if (section !== "characters" || !viewer) return;
  // A still character needs a single drawing.
  const moving = pose.clip !== "idle";
  viewer.show(moving ? (performance.now() / 1000) % 4 : 1, views);
  if (moving) posing = requestAnimationFrame(animate);
}

function renderPose() {
  if (!project) return;
  put($("#pose"), () => section === "characters" && selected() ? ["clip", "emotion"].map((g) => pick(g, pose[g], (v) => { pose[g] = v; feed(); animate(); }, g === "clip" ? t("Action", "Acción", "Action") : t("Emotion", "Emoción", "Émotion"))) : []);
}

/** Places the cameras in the stage. */
let views = "[]";
function layout() {
  if (section === "characters") return layoutPortrait();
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
  if (section !== "edit") return;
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
  document.body.dataset.section = section;
  renderTop();
  if (section === "project") return renderHome();
  renderSide("left");
  renderPose();
  if (section === "edit") renderTimeline();
  shownShot = current()?.shot.id;
  renderSide("right");
  layout();
  head();
}

/** Changes the section of the page. */
function go(name) {
  if (name === section) return;
  if (playing) play(false);
  document.activeElement?.blur();
  late.clear();
  localStorage.section = section = name;
  if (name === "project") { projects = null; measure(); }
  feed();
  render();
}

function pick(group, value, onpick, label, k = group) {
  return h("select", { "aria-label": label ?? group, "data-k": k, onchange: (e) => onpick(e.target.value) },
    meta.options[group].map((o) => h("option", { value: o.key, selected: o.key === value, title: o.hint ?? "" }, o.names[lang])));
}

const number = (value, oninput, props = {}) => h("input", { type: "number", value: +value.toFixed(2), step: 0.1, oninput: (e) => { if (e.target.value !== "" && e.target.checkValidity()) oninput(+e.target.value); }, ...props });

function renderTop() {
  if (!project) return;
  document.title = `${state.dirty ? "• " : ""}${project.title} — Animatra`;
  put($("#top"), () => {
    const ex = state.export;
    const names = [t("Project", "Proyecto", "Projet"), t("Editing", "Edición", "Montage"), t("Characters", "Personajes", "Personnages")];
    return [
      h("nav#sections", { "aria-label": "Animatra" }, SECTIONS.map((k, i) => h("button", { type: "button", "aria-current": k === section ? "page" : null, "data-k": k, onclick: () => go(k) }, names[i]))),
      h("span#file.grow", {}, h("b", {}, project.title), h("small", {}, state.dirty ? t("Unsaved changes", "Cambios sin guardar", "Modifications non enregistrées") : state.file ? t("Saved", "Guardado", "Enregistré") : "")),
      iconButton("undo", t("Undo", "Deshacer", "Annuler"), () => edit("undo", {}), { disabled: !state.undo, "data-k": "undo" }),
      iconButton("redo", t("Redo", "Rehacer", "Rétablir"), () => edit("redo", {}), { disabled: !state.redo, "data-k": "redo" }),
      button(t("Save", "Guardar", "Enregistrer"), save, state.dirty ? "" : ".quiet"),
      ex?.progress != null
        ? [h("progress", { value: ex.progress, "aria-label": t("Exporting", "Exportando", "Exportation") }), iconButton("close", t("Cancel", "Cancelar", "Annuler"), () => edit("__cancel_export", {}))]
        : h("button.main", { type: "button", disabled: !duration(), onclick: () => edit("__export", {}) }, t("Export video", "Exportar video", "Exporter la vidéo")),
    ].flat();
  });
}

// ---- project

const card = (title, ...content) => h("section.card.stack", {}, h("h2", {}, title), content);

/** Sounds of the whole film or of a shot, with their volume. */
const soundRows = (list) => list.map((a) => h("div.row", {},
  h("span.grow.cut", { title: a.path }, a.speech ? t("Generated voice", "Voz generada", "Voix générée") : a.path.split(/[\\/]/).pop()),
  number(a.gain, (gain) => drag("gain" + a.id, "update_audio", { audio: a.id, gain }), { min: 0, max: 4, step: 0.05, title: t("Volume", "Volumen", "Volume"), "aria-label": t("Volume", "Volumen", "Volume") }),
  !a.speech && iconButton("close", t("Remove", "Quitar", "Retirer"), () => edit("remove_audio", { audio: a.id }))));

/** What to show while the voices are not on the computer; null once they are. */
function installVoices() {
  const v = state.voices;
  if (v.installed) return null;
  if (!v.available) return h("p.muted", {}, t("There are no voices for this system.", "No hay voces para este sistema.", "Aucune voix pour ce système."));
  if (v.installing != null) return h("div.stack.tight", {}, h("small", {}, `${t("Downloading the voices…", "Descargando las voces…", "Téléchargement des voix…")} ${Math.round(v.installing * 100)} %`), h("progress.wide", { value: v.installing }));
  return h("div.stack", {},
    h("p.muted", {}, t("Your characters can speak: 10 voices in English, Spanish and French, made on your computer, free and without Internet.", "Tus personajes pueden hablar: 10 voces en español, inglés y francés, hechas en tu equipo, gratis y sin internet.", "Vos personnages peuvent parler : 10 voix en français, anglais et espagnol, créées sur votre ordinateur, gratuites et sans Internet.")),
    v.failed && h("p.error", {}, v.failed),
    button(t("Download the voices (135 MB)", "Descargar las voces (135 MB)", "Télécharger les voix (135 Mo)"), () => edit("__install_voices", {}), ".main"));
}

function voiceStatus() {
  if (state.voices.error) return state.voices.error;
  if (state.voices.busy) return t("Recording the lines…", "Grabando los diálogos…", "Enregistrement des répliques…");
  const n = project.audio.filter((a) => a.speech).length;
  return n ? `${n} ${t("lines with a voice", "diálogos con voz", "répliques avec voix")}` : t("The lines of the script get their voice by themselves.", "Los diálogos del guion reciben su voz solos.", "Les répliques du scénario reçoivent leur voix automatiquement.");
}

const size = (n) => {
  const [v, unit] = n < 1000 ? [n, "B"] : n < 1e6 ? [n / 1e3, "KB"] : n < 1e9 ? [n / 1e6, "MB"] : [n / 1e9, "GB"];
  return `${v.toLocaleString(LANGS[lang][0], { maximumFractionDigits: v < 100 && unit !== "B" ? 1 : 0 })} ${unit}`;
};

let measuring = null;
/** Reads again what the project takes on disk, after a pause so as not to follow every change. */
function measure(wait = 300) {
  measuring ??= setTimeout(async () => {
    try {
      const d = await call("__files");
      if (JSON.stringify(d) !== JSON.stringify(disk)) {
        disk = d;
        if (section === "project") renderHome();
      }
    } catch { /* The next change tries again. */ }
    measuring = null;
  }, wait);
}

function diskCard() {
  if (!disk) return null;
  const kinds = {
    project: t("Project", "Proyecto", "Projet"), video: "Video", subtitles: t("Subtitles", "Subtítulos", "Sous-titres"),
    partial: t("Unfinished video", "Video sin terminar", "Vidéo inachevée"), voice: t("Voice", "Voz", "Voix"), sound: t("Sound", "Sonido", "Son"),
  };
  const row = (f) => h("li.row", {},
    h("span.grow", {}, h("span.cut", { title: f.name }, f.text || f.name),
      h("small.cut", {}, [kinds[f.kind], f.text && f.name].filter(Boolean).join(" · "), f.unused && h("span.warn", {}, " · ", t("Not in use", "Sin usar", "Inutilisé")),
        f.kept && [" · ", t("Kept for Undo", "Se conserva para Deshacer", "Conservé pour Annuler")])),
    f.bytes == null ? h("span.error", {}, t("Missing", "Falta", "Manquant")) : h("span.size", {}, size(f.bytes)));
  const loose = disk.folders.flatMap((d) => d.files.filter((f) => f.unused).map((f) => ({ ...f, path: `${d.name}/${f.name}` })));
  return card(t("Disk space", "Espacio en disco", "Espace disque"),
    h("div.row", {}, h("span.grow.muted", {}, disk.saved ? t("This project", "Este proyecto", "Ce projet") : t("Not saved yet: only its sounds and videos take space.", "Todavía sin guardar: solo ocupan espacio sus sonidos y videos.", "Pas encore enregistré : seuls ses sons et vidéos prennent de la place.")), h("b.total", {}, size(disk.bytes))),
    disk.folders.map((d) => h("details.folder", { open: !folded.has(d.name), ontoggle: (e) => folded[e.target.open ? "delete" : "add"](d.name) },
      h("summary", { "data-k": "folder " + d.name }, h("span.grow.cut", { title: d.name }, d.main ? t("Project folder", "Carpeta del proyecto", "Dossier du projet") : d.name),
        h("small", {}, `${d.files.length} ${d.files.length === 1 ? t("file", "archivo", "fichier") : t("files", "archivos", "fichiers")}`), h("span.size", {}, size(d.bytes))),
      d.main && h("small.where", {}, d.name),
      h("ul", {}, d.files.map(row)))),
    loose.length > 0 && button(`${t("Delete unused files", "Borrar lo que está sin usar", "Supprimer les fichiers inutilisés")} (${size(loose.reduce((n, f) => n + f.bytes, 0))})`, () => cleanDialog(loose)));
}

function cleanDialog(files) {
  const go = button(t("Delete", "Borrar", "Supprimer"), async () => {
    go.disabled = true;
    try {
      const r = await call("__clean", { files: files.map((f) => f.path) });
      toast(`${t("Space freed:", "Espacio liberado:", "Espace libéré :")} ${size(r.bytes)}`);
    } catch (e) { toast(e.message, true); }
    closeDialog();
    measure(0);
  }, ".main");
  dialog(h("h2", {}, t("Delete these files?", "¿Borrar estos archivos?", "Supprimer ces fichiers ?")),
    h("p.muted", {}, t("No project in this folder uses them. They cannot be recovered.", "Ningún proyecto de esta carpeta los usa. No se podrán recuperar.", "Aucun projet de ce dossier ne les utilise. Ils ne pourront pas être récupérés.")),
    h("div.list", {}, files.map((f) => h("div", {}, h("span.grow.cut", { title: f.path }, f.path), h("span.size", {}, size(f.bytes))))),
    h("div.row.end", {}, cancel(), go));
}

function renderHome() {
  if (!project) return;
  if (!projects) {
    projects = [];
    call("__projects").then((l) => { projects = l; if (section === "project") renderHome(); }, (e) => toast(e.message, true));
  }
  put($("#home"), () => {
    const format = (w, hh, fps) => edit("set_format", { width: w, height: hh, fps });
    const known = FORMATS.some((f) => f[1] === project.width && f[2] === project.height);
    const sizes = [...FORMATS, ...(known ? [] : [[t("Custom", "Personalizado", "Personnalisé"), project.width, project.height]])];
    const total = Math.round(duration());
    const facts = [
      [t("Duration", "Duración", "Durée"), `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`],
      [t("Scenes", "Escenas", "Scènes"), project.scenes.length], [t("Shots", "Tomas", "Plans"), shots().length],
      [t("Characters", "Personajes", "Personnages"), project.characters.length],
    ];
    const speeds = FPS.includes(project.fps) ? FPS : [project.fps, ...FPS];
    const music = project.audio.filter((a) => !a.shot);
    return [h("div.stack", {},
      card(t("Film", "Corto", "Film"),
        h("label.stack.tight", {}, h("small", {}, t("Title", "Título", "Titre")), h("input#title", { type: "text", value: project.title, oninput: (e) => drag("title", "set_title", { title: e.target.value }) })),
        h("dl.facts", {}, facts.map(([k, v]) => h("div", {}, h("dt", {}, k), h("dd", {}, v))))),
      card(t("Style", "Estilo", "Style"),
        h("div.styles", { role: "group", "aria-label": t("Style", "Estilo", "Style") }, meta.options.style.map((o, i) => h("button", { type: "button", "aria-pressed": o.key === project.style, "data-k": o.key, onclick: () => edit("set_style", { style: o.key }) },
          h("i", { style: { backgroundPositionX: ["cartoon", "anime", "stop_motion"].indexOf(o.key) * 50 + "%" } }), o.names[lang])))),
      card(t("Video size", "Tamaño del video", "Taille de la vidéo"),
        h("div.sizes", { role: "group", "aria-label": t("Video size", "Tamaño del video", "Taille de la vidéo") }, sizes.map(([n, w, hh]) => h("button", { type: "button", "aria-pressed": w === project.width && hh === project.height, "data-k": `${w}x${hh}`, onclick: () => format(w, hh, project.fps) },
          h("i", { style: { aspectRatio: `${w} / ${hh}` } }), n, h("small", {}, `${w} × ${hh}`)))),
        h("label.row", {}, h("span.grow", {}, t("Frames per second", "Cuadros por segundo", "Images par seconde")),
          h("select.short", { "data-k": "fps", onchange: (e) => format(project.width, project.height, +e.target.value) }, speeds.map((f) => h("option", { value: f, selected: f === project.fps }, f))))),
      diskCard()),
    h("div.stack", {},
      card(t("Projects", "Proyectos", "Projets"),
        projects.length ? h("div.list", {}, projects.map((p) => button(p.name, () => leave("__open", { path: p.path })))) : h("p.muted", {}, t("No saved projects yet.", "Todavía no hay proyectos guardados.", "Aucun projet enregistré.")),
        button(t("New project", "Proyecto nuevo", "Nouveau projet"), () => leave("__new", { title: t("Untitled", "Sin título", "Sans titre") }))),
      card(t("Voices", "Voces", "Voix"),
        installVoices() ?? [
          h("label.row", {}, h("span.grow", {}, t("Generated voices", "Voces generadas", "Voix générées")), h("input", { type: "checkbox", checked: project.voices, "data-k": "voices", onchange: (e) => edit("set_voices", { on: e.target.checked }) })),
          h("p.muted", {}, voiceStatus())]),
      card(t("Music", "Música", "Musique"),
        music.length ? soundRows(music) : h("p.muted", {}, t("It plays during the whole film.", "Suena durante todo el corto.", "Elle accompagne tout le film.")),
        button(t("Add music", "Agregar música", "Ajouter une musique"), () => upload(null, 0.25))),
      state.export?.done && card("Video", h("p.muted.cut", {}, state.export.done), project.audio.some((a) => a.speech) && h("p.muted", {}, t("When you publish it, say in the description that the voices are AI-generated: their license asks for it.", "Al publicarlo, indica en la descripción que las voces son generadas por IA: su licencia lo pide.", "En le publiant, indiquez dans la description que les voix sont générées par IA : leur licence le demande.")), button(t("Download video", "Descargar video", "Télécharger la vidéo"), () => (location.href = "/api/video"), ".main")),
      card("Animatra",
        h("label.row", {}, h("span.grow", {}, t("Language", "Idioma", "Langue")),
          h("select.short", { onchange: (e) => setLang(+e.target.value) }, LANGS.map(([, n], i) => h("option", { value: i, selected: i === lang }, n)))),
        button(t("Connect AI", "Conectar IA", "Connecter une IA"), connectDialog)))];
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
  edit: {
    left: () => [["script", t("Script", "Guion", "Scénario"), scriptPanel]],
    right: () => [["shot", t("Shot", "Toma", "Plan"), shotPanel], ["assistant", t("Assistant", "Asistente", "Assistant"), assistantPanel]],
  },
  characters: {
    left: () => [["cast", t("Characters", "Personajes", "Personnages"), castPanel], ["library", t("Library", "Biblioteca", "Bibliothèque"), libraryPanel]],
    right: () => [["look", t("Look", "Aspecto", "Apparence"), lookPanel], ["assistant", t("Improve with AI", "Mejorar con IA", "Améliorer avec l'IA"), assistantPanel]],
  },
};
const shown = (side) => tab[section]?.[side];

function renderSide(side) {
  if (!project || !TABS[section]) return;
  const all = TABS[section][side]();
  const choose = (k) => {
    tab[section][side] = k;
    document.body.dataset.side = side;
    late.delete($(`#${side} .panel`));
    renderSide(side);
  };
  $(`#${side} .tabs`).replaceChildren(...all.map(([k, text]) => h("button", { type: "button", role: "tab", "aria-selected": k === shown(side), onclick: () => choose(k) }, text)));
  put($(`#${side} .panel`), all.find(([k]) => k === shown(side))[2]);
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

const selected = () => project && (person(character) ?? project.characters[0]);
const swatch = (d) => h("span.swatch", {}, ["hair_color", "skin", "top_color"].map((k) => h("i", { style: { background: d[k] } })));

function choose(id) {
  character = id;
  feed();
  render();
}

function castPanel() {
  const now = selected();
  const count = (id) => shots().filter(({ scene }) => scene.actors.some((a) => a.character === id)).length;
  const field = (text, long) => h(long ? "textarea" : "input", { ...(long ? { rows: 3 } : { type: "text" }), placeholder: text, "aria-label": text });
  const who = field(t("Name", "Nombre", "Nom"));
  const about = field(t("What is this character like? A tall girl with red hair and glasses…", "¿Cómo es? Una niña alta de pelo rojo y lentes…", "Comment est ce personnage ? Une grande fille aux cheveux roux, avec des lunettes…"), true);
  const add = async () => {
    if (!who.value.trim()) return who.focus();
    const before = new Set(project.characters.map((c) => c.id));
    const args = { name: who.value.trim(), description: about.value.trim() };
    document.activeElement?.blur();
    if (!(await edit("add_character", args))) return;
    choose(project.characters.find((c) => !before.has(c.id))?.id ?? character);
  };
  return h("div.stack", {},
    h("div", {}, project.characters.map((c) => h("button.person", { type: "button", "aria-pressed": c === now, "data-k": c.id, onclick: () => choose(c.id) },
      swatch(c.design),
      h("span.grow", {}, h("b.cut", {}, c.name), h("small", {}, `${name("species", c.design.species)} · ${count(c.id)} ${t("shots", "tomas", "plans")}`)),
      c.approved ? h("small.good", { title: t("Approved", "Aprobado", "Approuvé") }, "✓") : h("small.warn", {}, t("Proposal", "Propuesta", "Proposition"))))),
    h("details", { open: !project.characters.length }, h("summary", {}, t("Add a character", "Agregar un personaje", "Ajouter un personnage")),
      h("div.stack", {}, who, about, button(t("Add", "Agregar", "Ajouter"), add, ".main"))));
}

const voice = new Audio();
/** Plays a line with the voice of a character. */
async function listen(id, b) {
  b.disabled = true;
  try {
    const r = await fetch("/api/voice?character=" + encodeURIComponent(id));
    if (r.headers.get("Content-Type") !== "audio/wav") throw new Error((await r.json()).Err);
    URL.revokeObjectURL(voice.src);
    voice.src = URL.createObjectURL(await r.blob());
    await voice.play();
  } catch (e) {
    toast(e.message, true);
  }
  b.disabled = false;
}

function lookPanel() {
  const c = selected();
  if (!c) return h("p.muted", {}, t("Characters are proposed from the script.", "Los personajes se proponen a partir del guion.", "Les personnages sont proposés à partir du scénario."));
  const set = (field, value) => edit("update_character", { character: c.id, design: { [field]: value } });
  const slide = (field, value) => drag(c.id + field, "update_character", { character: c.id, design: { [field]: value } });
  const choice = (text, group) => [h("span", {}, text), pick(group, c.design[group], (v) => set(group, v), text)];
  const size = (text, field, min, max) => [h("span", {}, text), h("input", { type: "range", min, max, step: 0.01, value: c.design[field], "aria-label": text, oninput: (e) => slide(field, +e.target.value) })];
  const say = (field, value) => edit("update_character", { character: c.id, voice: { [field]: value } });
  const tone = (text, field) => [h("span", {}, text), h("input", { type: "range", min: 0.6, max: 1.6, step: 0.05, value: c.voice[field], "aria-label": text, oninput: (e) => drag(c.id + field, "update_character", { character: c.id, voice: { [field]: +e.target.value } }) })];
  const color = (text, field) => h("label", {}, h("input", { type: "color", value: c.design[field], oninput: (e) => slide(field, e.target.value) }), text);
  return h("div.stack", {},
    h("input.name", { type: "text", value: c.name, "aria-label": t("Name", "Nombre", "Nom"), oninput: (e) => e.target.value.trim() && drag(c.id + "name", "update_character", { character: c.id, name: e.target.value.trim() }) }),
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
    h("div.row", {}, h("h2.grow", {}, t("Voice", "Voz", "Voix")),
      state.voices.installed && h("button#listen", { type: "button", onclick: (e) => listen(c.id, e.currentTarget) }, icon("play"), t("Listen", "Escuchar", "Écouter"))),
    installVoices(),
    h("div.fields", {},
      h("span", {}, t("Speaker", "Persona", "Timbre")),
      h("select", { "data-k": "speaker", "aria-label": t("Voice", "Voz", "Voix"), onchange: (e) => say("speaker", +e.target.value) }, Array.from({ length: 10 }, (_, i) => h("option", { value: i + 1, selected: c.voice.speaker === i + 1 }, `${i < 5 ? t("Female", "Femenina", "Féminine") : t("Male", "Masculina", "Masculine")} ${(i % 5) + 1}`))),
      tone(t("Pitch", "Tono", "Hauteur"), "pitch"), tone(t("Speed", "Velocidad", "Vitesse"), "speed"),
      h("span", {}, t("Effect", "Efecto", "Effet")), pick("effect", c.voice.effect, (v) => say("effect", v), t("Effect", "Efecto", "Effet"))),
    button(t("Save to my library", "Guardar en mi biblioteca", "Enregistrer dans ma bibliothèque"), async () => {
      if (await edit("library_save", { character: c.id })) toast(c.name + " ✓");
      library = null;
    }),
    button(t("Delete character", "Borrar personaje", "Supprimer le personnage"), async () => {
      if (await edit("remove_character", { character: c.id })) toast(t(`${c.name} deleted. You can undo it.`, `${c.name} se borró. Puedes deshacerlo.`, `${c.name} supprimé. Vous pouvez annuler.`));
    }, ".quiet.bad"));
}

// ---- library

function libraryPanel() {
  if (!library) {
    call("library_list").then((r) => { library = r.startsWith("[") ? JSON.parse(r) : []; if (shown("left") === "library") renderSide("left"); }, (e) => toast(e.message, true));
    return h("p.muted", {}, "…");
  }
  if (!library.length) return h("p.muted", {}, t("Save here the characters you want to use in other films.", "Guarda aquí los personajes que quieras usar en otros cortos.", "Enregistrez ici les personnages à réutiliser dans d'autres films."));
  const target = selected();
  return library.map((c) => h("div.person", {},
    swatch(c.design),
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
    soundRows(project.audio.filter((a) => a.shot === id)),
    button(t("Use a recorded voice", "Usar una voz grabada", "Utiliser une voix enregistrée"), () => upload(id, 1)));
}

function upload(shot, gain) {
  h("input", { type: "file", accept: AUDIO, onchange: async (e) => {
    const f = e.target.files[0];
    if (!f) return;
    toast(t("Uploading…", "Subiendo…", "Envoi…"));
    try {
      const path = await api("audio?name=" + encodeURIComponent(f.name), { method: "POST", body: f });
      if (await edit("add_audio", { path, gain, ...(shot && { shot, voice: true }) })) toast(f.name + " ✓");
    } catch (err) {
      toast(err.message, true);
    }
  } }).click();
}

// ---- assistant

function assistantPanel() {
  const connect = button(t("Connect AI", "Conectar IA", "Connecter une IA"), connectDialog);
  if (!meta.chat) return h("div.stack", {}, h("p.muted", {}, t("This chat uses Claude Code, which is not installed on the computer that runs Animatra. You can connect another assistant and talk to it in its own window.", "Este chat usa Claude Code, que no está instalado en el equipo donde corre Animatra. Puedes conectar otro asistente y hablar con él en su propia ventana.", "Cette discussion utilise Claude Code, qui n'est pas installé sur l'ordinateur où tourne Animatra. Vous pouvez connecter un autre assistant et lui parler dans sa fenêtre.")), connect);
  // In the section of characters the request is about the one on screen.
  const about = section === "characters" && selected();
  const ideas = about ? [
    t(`Propose an improved look for ${about.name}, according to the story`, `Propón un mejor aspecto para ${about.name}, según la historia`, `Propose une meilleure apparence pour ${about.name}, selon l'histoire`),
    t(`Make ${about.name} more expressive`, `Haz a ${about.name} con más personalidad`, `Donne plus de personnalité à ${about.name}`),
    t(`Give ${about.name} colors that match the scenes`, `Dale a ${about.name} colores que combinen con las escenas`, `Donne à ${about.name} des couleurs assorties aux scènes`),
  ] : [];
  const talk = h("div#talk", { "aria-live": "polite" },
    !chat.messages.length && h("div.stack", {}, h("small", {}, t("Ask for a story, a change of camera or a new look. It uses your own Claude Code account.", "Pide una historia, un cambio de cámara o un nuevo aspecto. Usa tu propia cuenta de Claude Code.", "Demandez une histoire, un changement de caméra ou une nouvelle apparence. Votre compte Claude Code est utilisé.")), connect),
    chat.messages.map(([who, text]) => h("p." + who, {}, text)),
    chat.busy && h("p.busy", {}, t("Working on the film…", "Trabajando en el corto…", "Au travail sur le film…")));
  const area = h("textarea", { rows: 2, value: assistantPanel.draft ?? "", "aria-label": t("Message", "Mensaje", "Message"), oninput: () => (assistantPanel.draft = area.value),
    onkeydown: (e) => { if (e.key === "Enter" && !e.shiftKey && !e.isComposing) { e.preventDefault(); send(); } } });
  async function send() {
    let text = area.value.trim();
    if (!text || chat.busy) return;
    if (about && !text.toLowerCase().includes(about.name.toLowerCase())) text = `${about.name}: ${text}`;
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
  return [talk, ideas.length && !chat.busy && h("div.chips.ideas", {}, ideas.map((x) => button(x, () => { area.value = assistantPanel.draft = x; area.focus(); }))), h("div.row", {}, area, h("button.main", { type: "button", disabled: chat.busy, onclick: send }, t("Send", "Enviar", "Envoyer")))];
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
  if (shown("right") === "assistant") renderSide("right");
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
    projects = null;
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
        projects = null;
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
    projects = null;
    await refresh();
  } catch (e) {
    if (e.message !== "unsaved") return toast(e.message, true);
    dialog(h("h2", {}, t("There are unsaved changes", "Hay cambios sin guardar", "Des modifications ne sont pas enregistrées")),
      h("div.row.end", {}, cancel(), button(t("Discard them", "Descartarlos", "Les abandonner"), () => leave(tool, { ...args, discard: true })),
        button(t("Save", "Guardar", "Enregistrer"), async () => { if (await save()) leave(tool, args); }, ".main")));
  }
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
  if (e.target.matches("input:not([type=radio], [type=checkbox]), textarea, select") || $("#dialog").open || !project) return;
  if (mod && e.key.toLowerCase() === "z") edit(e.shiftKey ? "redo" : "undo", {});
  else if (mod && e.key.toLowerCase() === "y") edit("redo", {});
  else if (section !== "edit") return;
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
