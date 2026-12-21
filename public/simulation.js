const $ = (s) => document.querySelector(s),
  mode = document.body.className[0],
  icons = {
    git: "M6 3a3 3 0 1 0 .1 0M6 9v6m0 0a3 3 0 1 0 .1 0M18 3a3 3 0 1 0 .1 0M18 9q0 5-12 5",
    home: "M3 4h7v7H3zM14 4h7v7h-7zM3 15h7v6H3zM14 15h7v6h-7z",
    sync: "M20 9a9 9 0 0 0-16-3L2 9m0-6v6h6m-4 6a9 9 0 0 0 16 3l2-3m0 6v-6h-6",
    push: "M12 20V4m-7 7 7-7 7 7",
    pull: "M12 4v16m-7-7 7 7 7-7",
    clock: "M12 2a10 10 0 1 0 .1 0M12 6v6l4 2",
    file: "M5 2h9l5 5v15H5zM14 2v6h5M9 13h6m-6 4h4",
    sun: "M12 5a7 7 0 1 0 .1 0M12 5v14M12 8l3 3-3 3 2 2",
    bot: "M8 6l-6 6 6 6m8-12 6 6-6 6m-3-15-2 18",
    commit: "M7 12a5 5 0 1 0 10 0 5 5 0 1 0-10 0M2 12h5m10 0h5",
  };
const icon = (k) =>
    k
      ? '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="' +
        icons[k] +
        '"/></svg>'
      : "",
  btn = (t, f, k = "", c = "") =>
    '<button class="' +
    c +
    '" onclick="' +
    f +
    '">' +
    icon(k) +
    t +
    "</button>",
  esc = (s) =>
    s
      .replaceAll("&", "&amp;")
      .replaceAll("<", "&lt;")
      .replaceAll('"', "&quot;");
let repos = [
    "atlas-web",
    "atlas-api",
    "studio-mobile",
    "docs-interne",
    "design-system",
  ],
  ri = 0,
  historyView = false,
  split = false,
  pending = true,
  timer;
const files = ["search.ts", "SearchBar.tsx", "search.test.ts", "fr.json"],
  paths = ["src/lib", "src/components", "tests", "src/locales"],
  data = [
    [
      12,
      "export function normalize(text: string) {",
      "  return text.toLowerCase()",
      "  return text.trim().toLowerCase()",
      "}",
    ],
    [
      28,
      "export function matches(title: string, query: string) {",
      "  return title.includes(query)",
      "  const term = normalize(query)\n  return normalize(title).includes(term)",
      "}",
    ],
    [
      17,
      "function SearchBar() {",
      "  const delay = 500",
      "  const delay = 250",
      "}",
    ],
    [
      44,
      'test("spaces", () => {',
      '  expect(normalize(" X ")).toBe(" x ")',
      '  expect(normalize(" X ")).toBe("x")',
      "})",
    ],
    [4, "{", '  "search": "Filtrer"', '  "search": "Rechercher"', "}"],
  ];
const states = repos.map((_, i) => ({
  branch: i ? ["", "main", "develop", "main", "fix/icons"][i] : "feat/search",
  owner: i === 2 ? "Léa · Perso" : "Léa · Studio",
  left: i ? [i + 1] : [0, 1, 2, 3, 4],
  sel: i ? [] : [0],
  file: i,
  up: i ? 0 : 2,
  log: [
    "feat: ajouter le champ",
    "fix: stabiliser le tri",
    "refactor: isoler les filtres",
    "test: couvrir les listes",
    "chore: mettre à jour Vite",
  ],
  msg: "normaliser la recherche",
  type: "feat",
  scope: "search",
}));
let s = states[0];
function flash(t) {
  clearTimeout(timer);
  toast.textContent = t;
  toast.hidden = false;
  timer = setTimeout(() => (toast.hidden = true), 2400);
}
function modal(t, b, ok, f) {
  $("dialog").innerHTML =
    "<h2>" +
    t +
    "</h2>" +
    b +
    '<div class="row end">' +
    btn("Annuler", "closeBox()") +
    btn(ok, f, "", "primary") +
    "</div>";
  $("dialog").showModal();
}
function closeBox() {
  $("dialog").close();
}
function confirmAct(t, b, fn) {
  modal(t, "<p>" + b + "</p>", "Confirmer", "done()");
  window.done = () => {
    closeBox();
    fn();
    render();
  };
}

let rev = 0,
  entry = 0;
const examples = [
  [
    [
      "src/components/SearchBar.tsx",
      "  return <header />",
      '  return <header><input type="search" /></header>',
    ],
    [
      "src/lib/search.ts",
      "  return title === query",
      "  return title.includes(query)",
    ],
    ["src/locales/fr.json", '  "search": "Trouver"', '  "search": "Filtrer"'],
  ],
  [
    [
      "src/lib/sort.ts",
      "  return a.id - b.id",
      "  return a.title.localeCompare(b.title) || a.id - b.id",
    ],
    [
      "tests/sort.test.ts",
      "  expect(ids).toEqual([2, 1])",
      "  expect(ids).toEqual([1, 2])",
    ],
  ],
  [
    [
      "src/lib/filters.ts",
      "  return items",
      "  return items.filter(isVisible)",
    ],
    [
      "src/List.tsx",
      "  const rows = items.filter(isVisible)",
      "  const rows = filterItems(items)",
    ],
  ],
  [
    [
      "tests/list.test.ts",
      "  expect(rows).toBeDefined()",
      "  expect(rows).toHaveLength(3)",
    ],
  ],
  [
    ["package.json", '  "vite": "^6.0.0"', '  "vite": "^6.1.0"'],
    [
      "package-lock.json",
      '      "version": "6.0.0"',
      '      "version": "6.1.0"',
    ],
  ],
];
states.forEach(
  (st) =>
    (st.records = examples.map((group, i) => ({
      id: (87349215 - i * 126543).toString(16),
      age: i ? i + " h" : "12 min",
      items: group.map(([path, b, c], j) => ({
        path,
        blocks: [[4 + i + j, "", b, c, ""]],
      })),
    }))),
);
function snapshot() {
  const items = [...new Set(s.sel.map(fileOf))].map((f) => ({
    path: paths[f] + "/" + files[f],
    blocks: s.sel
      .filter((i) => fileOf(i) === f)
      .sort()
      .map((i) => data[i]),
  }));
  s.records.unshift({
    items,
    id: Date.now().toString(16).slice(-7),
    age: "à l’instant",
  });
}
function choose(i, j = 0) {
  rev = i;
  entry = j;
  render();
  $(".graph .selected").focus();
}
function graph() {
  return (
    "<div class=graph>" +
    s.log
      .map((x, i) => {
        const r = s.records[i],
          active = i === rev;
        return (
          '<div class=node><button class="revision ' +
          (active ? "active" : "") +
          '" aria-pressed="' +
          active +
          '" onclick="choose(' +
          i +
          ')"><span>' +
          esc(x) +
          "<small>" +
          r.id +
          " · " +
          r.age +
          "</small></span></button>" +
          (active
            ? "<div class=tree>" +
              r.items
                .map(({ path }, j) =>
                  btn(
                    "<span>" +
                      path.split("/").pop() +
                      "<small>" +
                      path.slice(0, path.lastIndexOf("/") + 1) +
                      "</small></span>",
                    "choose(" + i + "," + j + ")",
                    "file",
                    entry === j ? "selected on" : "",
                  ),
                )
                .join("") +
              "</div>"
            : "") +
          "</div>"
        );
      })
      .join("") +
    "</div>"
  );
}
function past() {
  if (!s.log.length) return "<div class=bar>Aucun commit</div>";
  const r = s.records[rev],
    item = r.items[entry];
  return (
    '<div class="bar summary">' +
    icon("commit") +
    "<b class=grow>" +
    esc(s.log[rev]) +
    "</b><code>" +
    r.id +
    "</code><small>Lecture seule</small></div><div class=bar>" +
    icon("file") +
    "<b class=grow>" +
    item.path +
    "</b>" +
    btn("Unifié", "split=false;render()", "", split ? "" : "on") +
    btn("Côte à côte", "split=true;render()", "", split ? "on" : "") +
    "</div>" +
    item.blocks.map((block) => diff(-1, block)).join("")
  );
}
function openRepo(i) {
  recent = [i, ...recent.filter((j) => j !== i)].slice(0, 8);
  rev = entry = panel = 0;
  ri = i;
  s = states[i];
  historyView = false;
  render();
  $("#repos .on")?.scrollIntoView({ block: "nearest" });
}
let query = "",
  view = 0,
  modeAdd = 0,
  provider = "Local",
  recent = [0, 2, 1],
  stars = new Set([0, 2]);
const root = "C:/Projets/",
  hosts = ["Local", "GitHub", "GitLab"],
  accounts = ["Léa · Perso", "Léa · Studio"];
states.forEach((v, i) => {
  v.path = root + repos[i];
  v.host = i === 2 ? "GitHub" : "GitLab";
});
for (const n of [
  "client-ios",
  "api-gateway",
  "outils-build",
  "agenda",
  "atlas-docs",
  "lib-ui",
  "site-vitrine",
]) {
  repos.push(n);
  states.push({
    ...states[2],
    path: root + n,
    log: [...states[2].log],
    records: [...states[2].records],
    left: [],
    sel: [],
    file: 0,
  });
}
let folded = false;
function setFolded(value) {
  folded = value;
  const toggle = $("#toggleRepos");
  const label = value ? "Afficher les dépôts" : "Masquer les dépôts";
  toggle.title = label;
  toggle.setAttribute("aria-label", label);
  toggle.setAttribute("aria-expanded", String(!value));
  $("#directory").inert = value;
  $(".grid").classList.toggle("folded", value);
  layoutPanes();
}
// Keep preferred widths across workspace renders and temporary window constraints.
const preferred = {};
const clamp = (n, min, max) => Math.max(min, Math.min(n, max));
function layoutPanes() {
  const grid = $(".grid");
  if (!grid) return;
  const compact = matchMedia("(max-width: 1150px)").matches;
  const min = [compact ? 200 : 218, 220];
  const budget = grid.clientWidth - 490;
  const sidebar = clamp(preferred.sidebar ?? (compact ? 200 : 250), min[0], budget - min[1]);
  const files = clamp(preferred.files ?? (compact ? 220 : 278), min[1], budget - (folded ? 42 : sidebar));
  const widths = [sidebar, files];
  const limits = [budget - files, budget - (folded ? 42 : sidebar)];
  grid.querySelectorAll(".divider").forEach((el, i) => {
    grid.style.setProperty("--" + el.dataset.pane, widths[i] + "px");
    el.setAttribute("aria-valuemin", min[i]);
    el.setAttribute("aria-valuemax", limits[i]);
    el.setAttribute("aria-valuenow", widths[i]);
    el.setAttribute("aria-valuetext", widths[i] + " pixels");
  });
}
window.addEventListener("resize", layoutPanes);
function installDividers() {
  const grid = $(".grid");
  for (const [pane, label] of [["sidebar","Dépôts"],["files","Fichiers et historique"]]) {
    const el = document.createElement("div");
    el.className = "divider";
    el.dataset.pane = pane;
    el.tabIndex = 0;
    el.setAttribute("role", "separator");
    el.setAttribute("aria-orientation", "vertical");
    el.setAttribute("aria-label", label);
    el.title = label + " · Glisser pour redimensionner, double-cliquer pour réinitialiser";
    const width = () => Number(el.getAttribute("aria-valuenow"));
    function resize(value) {
      preferred[pane] = clamp(value, Number(el.getAttribute("aria-valuemin")), Number(el.getAttribute("aria-valuemax")));
      layoutPanes();
    }
    el.onpointerdown = e => {
      if (e.button !== 0 || !e.isPrimary) return;
      const start = e.clientX;
      const initial = width();
      el.setPointerCapture(e.pointerId);
      grid.classList.add("sizing");
      el.onpointermove = move => {
        if (move.pointerId === e.pointerId) resize(Math.round(initial + move.clientX - start));
      };
    };
    el.onlostpointercapture = () => {
      el.onpointermove = null;
      grid.classList.remove("sizing");
    };
    el.ondblclick = () => {
      delete preferred[pane];
      layoutPanes();
    };
    el.onkeydown = e => {
      if (!["ArrowLeft","ArrowRight"].includes(e.key)) return;
      e.preventDefault();
      resize(width() + (e.key === "ArrowRight" ? 10 : -10));
    };
    grid.append(el);
  }
}
function directory() {
  return (
    '<div class="row heading"><div class="cap grow">Dépôts · ' +
    repos.length +
    "</div>" +
    btn("＋ Ajouter", "addRepo()", "", "add") +
    '</div><input id=q type=search aria-label="Rechercher un dépôt ou un compte" placeholder="Rechercher…" value="' +
    esc(query) +
    '" oninput="query=this.value;filterRows()"><div class=views>' +
    ["Tous", "Récents", "Favoris"]
      .map((t, i) => btn(t, "view=" + i + ";filterRows()"))
      .join("") +
    "</div><div id=repos></div>"
  );
}
function filterRows() {
  document
    .querySelectorAll(".views button")
    .forEach((el, i) => el.classList.toggle("on", view === i));
  let ids =
    view === 1
      ? recent
      : repos.map((_, i) => i).filter((i) => !view || stars.has(i));
  ids = ids.filter((i) =>
    [
      repos[i],
      states[i].owner,
      states[i].path,
      states[i].host,
      states[i].branch,
    ]
      .join(" ")
      .toLowerCase()
      .includes(query.toLowerCase().trim()),
  );
  $("#repos").innerHTML =
    ids
      .map(
        (i) =>
          '<div class="repoRow ' +
          (ri === i ? "on" : "") +
          '"><button title="' +
          esc(states[i].path) +
          '" onclick="openRepo(' +
          i +
          ')">' +
          icon("git") +
          "<span>" +
          esc(repos[i]) +
          "<small>" +
          esc(states[i].branch) +
          " · " +
          states[i].host +
          '</small></span></button><button class=star aria-label="Favori ' +
          esc(repos[i]) +
          '" aria-pressed="' +
          stars.has(i) +
          '" onclick="favorite(' +
          i +
          ')">' +
          (stars.has(i) ? "★" : "☆") +
          "</button></div>",
      )
      .join("") ||
    "<p class=mut>" +
      (query ? "Aucun résultat" : "Aucun favori") +
      "</p>" +
      btn("Voir tous les dépôts", "resetList()", "", "on");
}
function resetList() {
  view = 0;
  query = "";
  $("#q").value = "";
  filterRows();
}
function favorite(i) {
  stars.has(i) ? stars.delete(i) : stars.add(i);
  filterRows();
}
const val = (id) => $("#" + id)?.value.trim() || "";
function field(id, t, v = "", attr = "") {
  return (
    '<label for="' +
    id +
    '">' +
    t +
    '</label><input id="' +
    id +
    '" value="' +
    esc(v) +
    '" ' +
    attr +
    ">"
  );
}
function selectBox(id, t, arr, v, attr = "") {
  return (
    '<div><label for="' +
    id +
    '">' +
    t +
    '</label><select id="' +
    id +
    '" ' +
    attr +
    ">" +
    arr
      .map(
        (x) =>
          "<option " + (x === v ? "selected" : "") + ">" + esc(x) + "</option>",
      )
      .join("") +
    "</select></div>"
  );
}
function addRepo(i = 0) {
  modeAdd = i;
  provider = i === 1 || i === 4 ? "GitHub" : "Local";
  let d = $("dialog");
  d.innerHTML =
    "<div class=wizard><div class=row><h2 class=grow>" +
    (i === 4 ? "Publier " + esc(repos[ri]) : "Ajouter un dépôt") +
    "</h2><small>Simulation locale</small></div>" +
    (i === 4
      ? ""
      : "<div class=modes>" +
        ["Créer", "Cloner", "Importer", "Scanner"]
          .map((v, k) => btn(v, "addRepo(" + k + ")", "", k === i ? "on" : ""))
          .join("") +
        "</div>") +
    (i === 2 || i === 3
      ? field(
          "folder",
          i === 2 ? "Dossier du dépôt Git" : "Dossier à analyser",
          i === 2 ? root + "notes" : root + "Equipe",
          'oninput="clearScan()"',
        ) +
        (i === 3
          ? btn("Rechercher les dépôts", "scan()", "sync", "box scan") +
            "<div id=hits></div>"
          : "<p class=mut>Historique et origine conservés. Aucun fichier ne sera déplacé.</p>")
      : "<div class=pair>" +
        selectBox(
          "host",
          i === 1 ? "Source" : "Destination",
          i === 0 ? hosts : hosts.slice(1),
          provider,
          'onchange="changeHost()"',
        ) +
        "<div id=account></div></div><div id=remote></div>" +
        (i === 1
          ? field(
              "find",
              "Rechercher un dépôt distant",
              "",
              'type=search oninput="catalog()"',
            ) + "<div id=catalog></div>"
          : i === 4
            ? "<p>Publication sur une nouvelle origine. Les fichiers locaux restent inchangés.</p>"
            : field(
                "project",
                "Nom du dépôt",
                "",
                'placeholder="mon-projet" maxlength=60 oninput="suggest()"',
              ) + field("description", "Description (facultative)")) +
        (i === 4
          ? ""
          : field(
              "folder",
              "Dossier de destination",
              root,
              'oninput="this.dataset.custom=1"',
            ) +
            (i === 1
              ? "<div id=branches></div>"
              : field("initial", "Branche principale", "main")) +
            "<p class=mut>" +
            (i === 1
              ? "Historique complet, branche choisie à l’ouverture."
              : "Dépôt vide, sans commit initial.") +
            "</p>")) +
    '<div id=err class=minus role=alert></div><div class="row end">' +
    btn("Annuler", "closeBox()") +
    btn(
      [
        "Créer le dépôt",
        "Cloner",
        "Importer",
        "Importer la sélection",
        "Publier",
      ][i],
      "saveRepo()",
      "",
      "primary",
    ) +
    "</div></div>";
  if ($("#host")) changeHost();
  if (!d.open) d.showModal();
  $("#project,#find,#folder,#host")?.focus();
}
function changeHost() {
  provider = val("host");
  $("#account").innerHTML = selectBox(
    "identity",
    provider === "Local" ? "Identité Git" : "Compte",
    accounts,
    accounts[provider === "GitLab" ? 1 : 0],
    'onchange="accountChanged()"',
  );
  accountChanged();
}
function accountChanged() {
  $("#remote").innerHTML =
    provider === "Local" || modeAdd === 1
      ? ""
      : "<div class=pair>" +
        selectBox(
          "org",
          provider === "GitLab" ? "Groupe" : "Propriétaire",
          val("identity") === accounts[0]
            ? ["lea", "atelier"]
            : ["studio", "studio/atlas"],
        ) +
        selectBox("visibility", "Visibilité", ["Privée", "Publique"]) +
        "</div>";
  if (modeAdd === 1) catalog();
}
function catalog() {
  const names = (
    provider === "GitHub"
      ? ["portfolio", "weather-app", "notes-cli"]
      : ["atlas-worker", "infra", "ui-kit"]
  )
    .map((n) => (val("identity") === accounts[0] ? "lea/" : "studio/") + n)
    .filter((n) => n.includes(val("find").toLowerCase()));
  $("#catalog").innerHTML = names.length
    ? selectBox("source", "Dépôt", names, null, 'onchange="cloneChoice()"')
    : "<p>Aucun dépôt accessible trouvé.</p>";
  cloneChoice();
}
function cloneChoice() {
  let refs = val("source").endsWith("infra")
    ? ["trunk", "develop"]
    : ["main", "develop", "feat/export"];
  $("#branches").innerHTML = val("source")
    ? selectBox("initial", "Branche à ouvrir", refs)
    : "";
  suggest();
}
function suggest() {
  if (!$("#folder").dataset.custom)
    $("#folder").value =
      root + (val("project") || val("source").split("/").pop());
}
const clean = (p) => p.replaceAll("\\", "/").replace(/\/+$/, "");
const used = (p) =>
  states.some((v) => v.path.toLowerCase() === p.toLowerCase());
function clearScan() {
  if ($("#hits")) $("#hits").innerHTML = "";
}
function scan() {
  let p = clean(val("folder"));
  if (!p) return fail("Indiquez un dossier.");
  $("#err").textContent = "";
  $("#hits").innerHTML = ["service-mail", "web-client", "outils/scripts"]
    .map(
      (n) =>
        "<label class=row><input type=checkbox " +
        (used(p + "/" + n) ? "disabled" : "checked") +
        ' value="' +
        esc(p + "/" + n) +
        '">' +
        esc(n) +
        (used(p + "/" + n) ? " · déjà ajouté" : "") +
        "</label>",
    )
    .join("");
}
function fail(t) {
  $("#err").textContent = t;
}
function saveRepo() {
  let i = modeAdd,
    p = clean(val("folder")),
    paths =
      i === 3
        ? [...document.querySelectorAll("#hits input:checked")].map(
            (e) => e.value,
          )
        : [p];
  let branch = val("initial") || "main",
    name = i === 1 ? val("source").split("/").pop() : val("project");
  let meta = {
    host: provider,
    owner: val("identity") || accounts[1],
    org: val("org"),
    visibility: val("visibility"),
    description: val("description"),
  };
  if (
    provider !== "Local" &&
    i !== 1 &&
    states.some(
      (v, k) =>
        v.host === provider &&
        v.org === meta.org &&
        repos[k].toLowerCase() === (i === 4 ? repos[ri] : name).toLowerCase(),
    )
  )
    return fail("Ce nom existe déjà dans ce groupe.");
  if (i === 4) {
    Object.assign(s, meta);
    closeBox();
    render();
    flash("Publication simulée sur " + provider);
    return;
  }
  if (
    i === 0 &&
    (!/^[a-z0-9_-][a-z0-9._-]*$/i.test(name) ||
      !val("initial") ||
      !/^[-\w.]+(?:\/[-\w.]+)*$/.test(branch) ||
      branch.includes(".."))
  )
    return fail("Vérifiez le nom du dépôt et la branche principale.");
  if (i === 1 && !name) return fail("Sélectionnez un dépôt accessible.");
  if (!paths.length)
    return fail("Lancez une recherche et sélectionnez au moins un dépôt.");
  if (paths.some((v) => !v || v.endsWith(":") || used(v)))
    return fail("Dossier manquant ou déjà enregistré.");
  const start = repos.length;
  for (const path of paths) {
    repos.push(name || path.split("/").pop());
    states.push({
      ...meta,
      path,
      branch,
      refs: i === 1 ? [...$("#initial").options].map((o) => o.value) : [branch],
      left: [],
      file: 0,
      sel: [],
      up: 0,
      log: i ? [...states[0].log] : [],
      records: i ? [...states[0].records] : [],
      msg: "",
      type: "feat",
      scope: "",
    });
  }
  query = "";
  view = 0;
  closeBox();
  openRepo(start);
  flash(
    paths.length === 1
      ? "Dépôt ajouté · simulation"
      : paths.length + " dépôts ajoutés · simulation",
  );
}
function codex() {
  modal(
    "Demande Codex",
    "<p>Publier les commits de <b>atlas-web</b> sur origin/" +
      esc(states[0].branch) +
      " ?</p><p>" +
      states[0].owner +
      " · " +
      states[0].up +
      " commit(s) à pousser</p>",
    "Autoriser ce push",
    "decide(true)",
  );
  $("dialog button").textContent = "Refuser";
  $("dialog button").onclick = () => decide(false);
}
function decide(ok) {
  pending = false;
  if (ok) states[0].up = 0;
  closeBox();
  render();
  flash(ok ? "Push simulé" : "Demande refusée");
}

function pick() {
  modal(
    "Identité du dépôt",
    "<select id=choice>" +
      ["Léa · Studio", "Léa · Perso"]
        .map(
          (v) =>
            "<option " +
            (s.owner === v ? "selected" : "") +
            ">" +
            v +
            "</option>",
        )
        .join("") +
      "</select><p>GitLab · Studio / GitHub · Perso</p>",
    "Appliquer",
    "applyChoice()",
  );
}
function applyChoice() {
  s.owner = choice.value;
  closeBox();
  render();
}
function branchPicker() {
  s.refs ??= [...new Set([s.branch, "main", "develop", "feat/search"])];
  return (
    '<div class=branch><button id=branchTrigger class=box aria-expanded=false aria-controls=branchMenu onclick="showBranches()">' +
    icon("git") +
    esc(s.branch) +
    ' ⌄</button><div hidden id=branchMenu><input id=branchFilter type=search aria-label="Rechercher une branche" placeholder="Rechercher une branche…" oninput="filterBranches()">' +
    s.refs
      .map(
        (v, i) =>
          '<button aria-pressed="' +
          (s.branch === v) +
          '" class="' +
          (s.branch === v ? "on" : "") +
          '" onclick="changeBranch(' +
          i +
          ')">' +
          icon("git") +
          esc(v) +
          "<span class=grow></span>" +
          (v === "main" ? "<span class=mut>Protégée</span>" : "") +
          (s.branch === v ? " ✓" : "") +
          "</button>",
      )
      .join("") +
    "<div hidden id=noBranch><small>Aucune branche trouvée</small></div></div></div>"
  );
}
function filterBranches() {
  let found = false;
  document.querySelectorAll("#branchMenu button").forEach((el, i) => {
    const match = s.refs[i]
      .toLowerCase()
      .includes($("#branchFilter").value.trim().toLowerCase());
    el.style.display = match ? "" : "none";
    found ||= match;
  });
  $("#noBranch").hidden = found;
}
function hideBranches() {
  $("#branchMenu").hidden = true;
  $("#branchTrigger").setAttribute("aria-expanded", "false");
}
function showBranches() {
  if (!$("#branchMenu").hidden) return hideBranches();
  $("#branchMenu").hidden = false;
  $("#branchTrigger").setAttribute("aria-expanded", "true");
  $("#branchFilter").value = "";
  filterBranches();
  $("#branchFilter").focus();
}
function changeBranch(i) {
  s.branch = s.refs[i];
  render();
  $("#branchTrigger").focus();
}
for (const ev of ["pointerdown", "focusin"])
  document.addEventListener(ev, (e) => {
    if (!e.target.closest(".branch")) hideBranches();
  });
document.addEventListener("keydown", (e) => {
  if ($("#branchMenu").hidden) return;
  const rows = [...document.querySelectorAll("#branchMenu button")].filter(
    (b) => b.style.display !== "none",
  );
  if (e.key === "Escape") {
    e.preventDefault();
    hideBranches();
    $("#branchTrigger").focus();
  }
  if (e.key === "Enter" && e.target.id === "branchFilter") {
    e.preventDefault();
    rows[0]?.click();
  }
  if (["ArrowUp", "ArrowDown"].includes(e.key) && rows.length) {
    e.preventDefault();
    const i = rows.indexOf(e.target);
    rows[
      e.key === "ArrowDown"
        ? (i + 1) % rows.length
        : i <= 0
          ? rows.length - 1
          : i - 1
    ].focus();
  }
});
const fileOf = (i) => Math.max(0, i - 1);
function diff(i, block) {
  let [n, a, b, c, d] = i < 0 ? block : data[i],
    on = s.sel.includes(i);
  function lines(side) {
    let j = n;
    return (
      "<pre>" +
      [
        [a, ""],
        [b, "rem"],
        [c, "ins"],
        [d, ""],
      ]
        .map(([v, k]) =>
          side === k || !v
            ? ""
            : v
                .split("\n")
                .map(
                  (l) =>
                    '<div class="line ' +
                    k +
                    '"><span>' +
                    (k === "rem" && !side ? n + Number(!!a) : j++) +
                    "</span>" +
                    (k === "rem" ? "− " : k ? "+ " : "  ") +
                    esc(l) +
                    "</div>",
                )
                .join(""),
        )
        .join("") +
      "</pre>"
    );
  }
  if (i < 0)
    return (
      "<div class=hunk><code>@@ −" +
      n +
      "," +
      (1 + Number(!!a) + Number(!!d)) +
      " +" +
      n +
      "," +
      (Number(!!a) + Number(!!d) + c.split("\n").length) +
      " @@</code></div>" +
      (split
        ? "<div class=split>" + lines("ins") + lines("rem") + "</div>"
        : lines(""))
    );
  return (
    '<label class="hunk ' +
    (on ? "chosen" : "") +
    '"><input type=checkbox ' +
    (on ? "checked" : "") +
    ' onchange="toggle(' +
    i +
    ')"><code>@@ −' +
    n +
    ",3 +" +
    n +
    "," +
    (i === 1 ? 4 : 3) +
    " @@</code><span class=grow></span>" +
    (on ? "Sélectionné" : "Sélectionner le bloc") +
    "</label>" +
    (split
      ? "<div class=split>" + lines("ins") + lines("rem") + "</div>"
      : lines(""))
  );
}
function toggle(i) {
  s.sel = s.sel.includes(i) ? s.sel.filter((v) => v !== i) : [...s.sel, i];
  render();
  let el =
    document.querySelectorAll(".hunk input")[
      s.left.filter((v) => fileOf(v) === s.file).indexOf(i)
    ];
  el.focus();
}
function message() {
  return s.type + (s.scope ? "(" + s.scope + ")" : "") + ": " + s.msg;
}
function update() {
  $("#preview").textContent = message();
  $("#submit button").disabled =
    !s.sel.length || !s.msg.trim() || s.branch === "main";
}
function commit() {
  confirmAct(
    "Créer le commit ?",
    esc(message()) +
      "<br>" +
      s.sel.length +
      " bloc(s) sur " +
      esc(s.branch) +
      " · " +
      s.owner,
    () => {
      snapshot();
      s.log.unshift(message());
      s.left = s.left.filter((i) => !s.sel.includes(i));
      s.sel = [];
      s.file = fileOf(s.left[0] ?? 0);
      s.up++;
      s.msg = "";
      flash("Commit créé · " + s.left.length + " bloc(s) restant(s)");
    },
  );
}
function sync(k) {
  if (k === "Push" && s.up)
    confirmAct(
      "Push vers origin/" + esc(s.branch),
      s.up + " commit(s) · " + s.owner,
      () => {
        s.up = 0;
        flash("Push simulé");
      },
    );
  else {
    flash("Vérification en cours…");
    setTimeout(
      () =>
        flash(
          k === "Pull" && s.left.length
            ? "Pull suspendu · modifications locales"
            : "Références à jour",
        ),
      650,
    );
  }
}
let panel = 0;
function switchPanel(i) {
  const old = $("#tab" + panel).getBoundingClientRect();
  const changed = panel !== i;
  if (!panel) rev = entry = 0;
  panel = i;
  render();
  const tab = $("#tab" + i);
  tab.focus();
  if (changed && matchMedia("(prefers-reduced-motion: no-preference)").matches) {
    const current = tab.getBoundingClientRect();
    tab.animate(
      [
        { transform: `translateX(${old.left - current.left}px) scaleX(${old.width / current.width})` },
        { transform: "none" },
      ],
      { duration: 180, easing: "ease-out", pseudoElement: "::after" },
    );
  }
}
function tabs(count) {
  return (
    '<div class=tabs role=tablist aria-label="Activité du dépôt">' +
    ["Fichiers modifiés · " + count, "Derniers commits"]
      .map(
        (t, i) =>
          "<button role=tab id=tab" +
          i +
          " aria-controls=content aria-selected=" +
          (panel === i) +
          " tabindex=" +
          (panel === i ? 0 : -1) +
          ' onclick="switchPanel(' +
          i +
          ')" onkeydown="if(event.key===&quot;ArrowRight&quot;||event.key===&quot;ArrowLeft&quot;){event.preventDefault();switchPanel(1-panel)}">' +
          t +
          "</button>",
      )
      .join("") +
    "</div><div role=tabpanel id=content tabindex=0 aria-labelledby=tab" +
    panel +
    ">"
  );
}
function render() {
  let A = mode === "A",
    fs = [...new Set(s.left.map(fileOf))],
    f = s.file;
  $("#workspace").innerHTML =
    "<div class=tools><b>" +
    esc(repos[ri]) +
    "</b>" +
    branchPicker() +
    "<div class=grow></div>" +
    (s.host === "Local"
      ? btn("Publier", "addRepo(4)", "push", "box")
      : ["Fetch", "Pull", "Push"]
          .map((k, i) =>
            btn(
              k + (i === 2 ? " " + s.up : ""),
              "sync(&quot;" + k + "&quot;)",
              ["sync", "pull", "push"][i],
            ),
          )
          .join("")) +
    (ri === 0 && pending ? btn("Codex · 1", "codex()", "bot", "on") : "") +
    btn(
      "<span class=avatar>LM</span><span class=owner>" + s.owner + "</span>",
      "pick(true)",
    ) +
    "</div>" +
    ('<section class=grid><div class=rail><button id=toggleRepos aria-controls=directory onclick="setFolded(!folded)">' +
      '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true"><rect x="2" y="4" width="20" height="16" rx="3"/><path d="M9 4v16"/><path class=arrow d="m17 9-3 3 3 3"/></svg></button><nav id=directory aria-label="Dépôts">' +
      directory() +
      "</nav></div><aside class=files>" +
      tabs(fs.length) +
      (panel
        ? s.log.length
          ? graph()
          : "<p>Aucun commit</p>"
        : fs.length
          ? fs
              .map((i) =>
                btn(
                  "<span class=grow>" +
                    files[i] +
                    "<small>" +
                    paths[i] +
                    "</small></span><span class=plus>+" +
                    s.left
                      .filter((v) => fileOf(v) === i)
                      .reduce((a, v) => a + (v === 1 ? 2 : 1), 0) +
                    "</span><span class=minus>−" +
                    s.left.filter((v) => fileOf(v) === i).length +
                    "</span>",
                  "s.file=" + i + ";historyView=false;render()",
                  "file",
                  "file " + (i === f && !historyView ? "on" : ""),
                ),
              )
              .join("")
          : "<p>Aucun fichier modifié</p>") +
      "</div></aside><article class=diff>" +
      (panel
        ? past()
        : !fs.length
          ? "<div class=bar>Aucune modification locale</div>"
          : "<div class=bar>" +
            icon("file") +
            "<b class=grow>" +
            paths[f] +
            "/" +
            files[f] +
            "</b>" +
            btn("Unifié", "split=false;render()", "", split ? "" : "on") +
            btn("Côte à côte", "split=true;render()", "", split ? "on" : "") +
            "</div>" +
            s.left
              .filter((i) => fileOf(i) === f)
              .map(diff)
              .join("")) +
      "</article><section class=commit><div class=row><b class=grow>Commit</b><small>" +
      s.sel.length +
      " / " +
      s.left.length +
      ' blocs</small></div><div class="row fields"><div><label for=type>Type</label><select id=type onchange="s.type=this.value;update()">' +
      ["feat", "fix", "refactor", "test", "docs", "chore"]
        .map(
          (t) =>
            "<option " +
            (s.type === t ? "selected" : "") +
            ">" +
            t +
            "</option>",
        )
        .join("") +
      '</select></div><div style="' +
      (A ? "width:150px" : "") +
      '"><label for=scope>Portée</label><input id=scope value="' +
      esc(s.scope) +
      '" oninput="s.scope=this.value;update()"></div><div class=grow><label for=msg>Description</label><input id=msg value="' +
      esc(s.msg) +
      '" oninput="s.msg=this.value;update()"></div></div><div class="' +
      (A ? "row" : "") +
      '" style="margin-top:20px"><code class=grow id=preview style="overflow-wrap:anywhere;display:block"></code><div id=submit style="margin-top:10px">' +
      btn("Créer le commit", "commit()", "commit", "primary") +
      "</div></div>" +
      (s.branch === "main"
        ? "<p class=minus>Branche protégée · changez de branche.</p>"
        : "") +
      "</section></section><footer>" +
      icon("git") +
      esc(s.branch) +
      "　 ·　 " +
      s.host +
      "<span class=grow></span>Simulation locale　 ·　 " +
      (s.host === "Local" ? "Hors ligne" : "Fetch toutes les 5 min") +
      "</footer>");
  filterRows();
  $("#repos .repoRow.on")?.scrollIntoView({ block: "nearest" });
  $(".grid").classList.toggle("past", !!panel);
  installDividers();
  setFolded(folded);
  if (!panel) update();
}
document.onkeydown = (e) => {
  if ($("dialog").open) return;
  if (e.ctrlKey && e.key === "k") {
    e.preventDefault();
    setFolded(false);
    $("#q").focus();
    $("#q").select();
  }
  if (e.ctrlKey && e.key === "Enter" && !panel && !$("#submit button").disabled)
    commit();
};
render();
