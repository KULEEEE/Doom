"use strict";

const databaseView = byId("db-content");
const dbLabel = (ko, en) => language === "en" ? en : ko;
const operation = (name, args) => api("/database", "POST", {name, arguments: args});
let databaseGeneration = 0;
let dbSection = "memory";
let graphMobile = window.matchMedia("(max-width: 600px)").matches;
const dbTabs = {
  memory: ["기억 그래프","Memory graph"], originals: ["원문 그래프","Source graph"], sessions: ["세션","Sessions"],
  schedules: ["예약","Schedules"], metrics: ["측정","Metrics"]
};

function dbTable(parent, data, columns, select) {
  const wrap = element("div","","db-table");
  const table = element("table");
  const head = element("tr");
  for (const [,ko,en] of columns) head.append(element("th",dbLabel(ko,en)));
  table.append(head);
  for (const row of data) {
    const tr = element("tr");
    columns.forEach(([key],i) => {
      const cell = element("td");
      const text = String(row[key] ?? "—");
      if (i === 0 && select) cell.append(button(text,() => select(row)));
      else cell.textContent = text;
      tr.append(cell);
    });
    table.append(tr);
  }
  wrap.append(table);
  parent.append(wrap);
}

function dbForm(parent, fields, label, submit) {
  const form = element("form","","db-form");
  for (const [key,title,initial,type="text"] of fields) {
    const wrap = element("label",title);
    const node = element(Array.isArray(type) ? "select" : type === "textarea" ? "textarea" : "input");
    if (Array.isArray(type)) {
      for (const name of type) node.append(new Option(name,name));
    } else if (type !== "textarea") node.type=type;
    node.name=key;
    if (type === "checkbox") node.checked=Boolean(initial);
    else node.value=initial ?? "";
    wrap.append(node);
    form.append(wrap);
  }
  const save=element("button",label,"primary");
  const error=element("p","","message error"); error.hidden=true;
  form.append(save,error);
  form.addEventListener("submit",async event=>{
    event.preventDefault();
    save.disabled=true;
    try { await submit(Object.fromEntries(new FormData(form)),form); error.hidden=true; }
    catch(e){error.textContent=t(e.message);error.hidden=false;}
    finally{save.disabled=false;}
  });
  parent.append(form);
  return form;
}

function displayRecord(parent,record){
  parent.replaceChildren(element("pre",JSON.stringify(record,null,2)));
}

async function showDatabase(focusSearch){
  const generation=++databaseGeneration;
  const data=await api("/database");
  if (generation!==databaseGeneration || !state.token) return;
  databaseView.replaceChildren();
  const tabs=element("nav","","db-tabs");
  for (const [key,labels] of Object.entries(dbTabs)){
    const tab=button(dbLabel(...labels),()=>{dbSection=key;reloadDatabase();});
    tab.setAttribute("aria-pressed",String(dbSection===key));
    tabs.append(tab);
  }
  databaseView.append(tabs);
  const detail=element("section","","db-detail");
  const heading=(ko,en,count)=>databaseView.append(element("h3",dbLabel(ko,en)+" · "+count));
  if(dbSection==="sessions"){
    heading("세션","Sessions",data.sessions.length);
    dbTable(databaseView,data.sessions,[["topic","주제","Topic"],["bot","Bot","Bot"],["status","상태","Status"],["start","시작 (UTC)","Started (UTC)"]],row=>displayRecord(detail,row));
  }else if(dbSection==="memory"){
    renderMemoryGraph(databaseView,data.memory,data.relations);
    const panel = element("details");
    panel.append(element("summary", dbLabel("기억 및 관계 검색", "Search memories and relationships")));
    dbForm(panel,[["query",dbLabel("검색어","Search terms")],["expand",dbLabel("관계 확장","Include related records"),true,"checkbox"]],dbLabel("검색","Search"),async f=>{
      const results=await operation("memory_search",{query:f.query,expand:!!f.expand});
      detail.replaceChildren();
      for(const r of results.originals){
        detail.append(button("#"+r.source+" · "+r.topic,async()=>{try{displayRecord(detail,await operation("source",{id:r.source}));}catch(e){displayRecord(detail,e.message);}}),element("p",r.output.slice(0,280)));
      }
      for (const edge of results.original_links) {
        const row = element("div");
        row.append(element("span", "#" + edge.src + " → #" + edge.dst + " · " + graphRelation(edge)),
          button(dbLabel("연결 원문", "Linked source") + " #" + edge.source, async () => {
            try { displayRecord(detail, await operation("source", {id:edge.source})); }
            catch (error) { displayRecord(detail, error.message); }
          }));
        detail.append(row);
      }
      detail.append(element("pre",JSON.stringify({memory:results.memory,related:results.related},null,2)));
    });
    panel.append(detail);
    databaseView.append(panel);

  }else if(dbSection==="originals"){
    const originals = data.original_nodes.map(record => ({
      key: record.id, title: "#" + record.id + " · " + record.topic,
      retention: record, body: record.prompt, source: record.id, bot: record.bot, botName: record.bot_name
    }));
    renderOriginalGraph(databaseView, originals, data.original_edges);
    if (focusSearch && byId("database-dialog").open) databaseView.querySelector(".original-search input")?.focus();
  }else if(dbSection==="schedules"){
    heading("예약","Schedules",data.schedules.length);
    for(const r of data.schedules){
      const row=element("div","","usage-entry");
      row.append(element("strong",r.timing+" · "+new Date(r.next_at*1000).toLocaleString(language)),element("p",r.prompt));
      databaseView.append(row);
    }
  }else{
    const summary = element("section",dbLabel("측정 중…","Measuring…"),"memory-metrics");
    databaseView.append(summary);
    const active=()=>generation===databaseGeneration && state.token && byId("database-dialog").open;
    async function measure(){
      if(!active()) return;
      if(!summary.childElementCount || (!document.hidden && !summary.querySelector("input:focus,select:focus"))){
        try {
          const data=await api("/memory-metrics");
          if(active()) renderMetrics(summary,data);
        } catch {
          if(active()) summary.textContent=dbLabel("측정값을 불러오지 못했습니다.","Metrics unavailable.");
        }
      }
      if(active()) setTimeout(measure,60000);
    }
    measure();
    const trials=data.experiments.filter(x=>x.source!=null);
    if(trials.length) databaseView.append(element("p",dbLabel("검색 실험 적중률","Retrieval hit rate")+" · "+
      ["plain","expanded"].map((key,i)=>(i?dbLabel("관계 확장","Expanded"):dbLabel("기본","Plain"))+" "+
      (100*trials.filter(x=>x[key]).length/trials.length).toFixed(1)+"%").join(" · ")+" (n="+trials.length+")"));
    heading("최근 모델 턴","Recent model turns",data.runs.length);
    dbTable(databaseView,data.runs,[["turn","턴","Turn"],["parent","위임한 턴","Parent"],["topic","주제","Topic"],["status","상태","Status"],["input","입력","Input"],["output","출력","Output"]],row=>displayRecord(detail,row));
    heading("개발 사용량","Development usage",data.metrics.length);
    dbTable(databaseView,data.metrics,[["task","작업","Task"],["model","모델","Model"],["requests","요청","Requests"],["tokens","토큰","Tokens"]]);
    heading("검색 비교","Retrieval comparisons",data.experiments.length);
    dbTable(databaseView,data.experiments,[["query","질문","Question"],["budget","바이트 예산","Bytes"],["plain","원문 적중","Plain hit"],["expanded","관계 적중","Expanded hit"]],row=>displayRecord(detail,row));
  }
  if (dbSection !== "memory") databaseView.append(detail);
}

function reloadDatabase(focusSearch = false){
  showDatabase(focusSearch).catch(e=>{databaseView.replaceChildren(element("p",t(e.message)));});
}
byId("database").addEventListener("click",()=>{byId("database-dialog").showModal();reloadDatabase();});
byId("original-search").addEventListener("click",()=>{
  dbSection="originals";
  byId("database-dialog").showModal();
  reloadDatabase(true);
});
byId("db-close").addEventListener("click",()=>byId("database-dialog").close());
byId("language").addEventListener("change",()=>{if(byId("database-dialog").open)reloadDatabase();});
window.addEventListener("resize",()=>{
  const mobile=window.matchMedia("(max-width: 600px)").matches;
  if(mobile!==graphMobile){graphMobile=mobile;if(byId("database-dialog").open && (dbSection==="memory" || dbSection==="originals"))reloadDatabase();}
});

function graphSvg(tag,attributes){
  const node=document.createElementNS("http://www.w3.org/2000/svg",tag);
  for(const [name,value] of Object.entries(attributes))node.setAttribute(name,value);
  return node;
}

function graphRelation(edge) {
  if (edge.derived) return dbLabel("같은 원문", "Shared source");
  if (edge.relation === "delivered") return dbLabel("답변에 전달", "Delivered to answer");
  if (edge.relation === "cited") return dbLabel("답변에서 인용", "Cited in answer");
  if (edge.relation === "next_turn") return dbLabel("다음 턴", "Next turn");
  if (edge.relation === "resumes") return dbLabel("작업 재개", "Resumes work");
  return edge.relation;
}

function renderOriginalGraph(parent, originals, relations) {
  if (!originals.length) {
    parent.append(element("p", dbLabel("저장된 원문이 없습니다.", "No saved sources.")));
    return;
  }

  const records = new Map(originals.map(record => [record.key, record]));
  const edges = relations.filter(edge => records.has(edge.src) && records.has(edge.dst));
  const neighbors = new Map(originals.map(record => [record.key, new Set()]));
  for (const edge of edges) {
    neighbors.get(edge.src).add(edge.dst);
    neighbors.get(edge.dst).add(edge.src);
  }
  const ordered = [];
  const components = [];
  const seen = new Set();
  for (const record of originals) {
    if (seen.has(record.key)) continue;
    const queue = [record.key];
    components.push(queue);
    seen.add(record.key);
    for (let i = 0; i < queue.length; i++) {
      const key = queue[i];
      for (const neighbor of neighbors.get(key)) {
        if (!seen.has(neighbor)) { seen.add(neighbor); queue.push(neighbor); }
      }
    }
    queue.sort((a, b) => a - b);
    for (const key of queue) ordered.push(key);
  }

  const controls = element("div", "", "graph-controls");
  const searchLabel = element("label", dbLabel("원문 검색", "Search sources"), "original-search");
  const searchInput = element("input");
  searchInput.type = "search";
  searchInput.maxLength = 300;
  searchInput.autocomplete = "off";
  searchLabel.append(searchInput);
  const searchStatus = element("p", "", "original-search-status");
  searchStatus.setAttribute("role", "status");
  const drawing = element("div", "", "original-graph");
  const source = element("section", "", "graph-source");
  source.setAttribute("aria-live", "polite");
  const svg = graphSvg("svg", {role: "group", "aria-label": dbLabel("원문과 관계", "Sources and relationships"), preserveAspectRatio: "none"});
  const positions = new Map();
  const nodeElements = new Map();
  const edgeElements = [];
  // Lay each conversation out from its earliest turn along an expanding spiral.
  const botGroups = new Map();
  for (const key of ordered) {
    const record = records.get(key);
    const bot = record.bot ?? null;
    if (!botGroups.has(bot)) botGroups.set(bot, []);
    botGroups.get(bot).push(key);
  }
  const groups = [...botGroups.entries()].map(([bot, keys]) => {
    keys.sort((a, b) => a - b);
    const points = keys.map((key, index) => {
      const angle = Math.sqrt(index) * 1.5;
      const radius = angle * 20;
      return {key, x: radius * Math.cos(angle), y: radius * Math.sin(angle)};
    });
    const xs = points.map(point => point.x), ys = points.map(point => point.y);
    const name = bot === -1 ? "Doom" : bot === null
      ? dbLabel("레거시 · 봇 정보 없음", "Legacy · unknown bot")
      : records.get(keys[0]).botName || dbLabel(`삭제된 Bot #${bot}`, `Deleted bot #${bot}`);
    return {points, name, minX: Math.min(...xs), minY: Math.min(...ys),
      width: Math.max(...xs) - Math.min(...xs) + 90,
      height: Math.max(...ys) - Math.min(...ys) + 115};
  });
  const targetWidth = Math.max(200, Math.sqrt(groups.reduce((sum, group) => sum + group.width * group.height, 0)) * (graphMobile ? 0.9 : 1.4));
  const groupGap = 50;
  let left = 0, top = 0, rowHeight = 0, graphWidth = 0;
  for (const group of groups) {
    if (left > 0 && left + group.width > targetWidth) {
      top += rowHeight + groupGap;
      left = 0;
      rowHeight = 0;
    }
    for (const point of group.points) {
      positions.set(point.key, {x: left + point.x - group.minX + 45, y: top + point.y - group.minY + 70});
    }
    group.x = left;
    group.y = top;
    graphWidth = Math.max(graphWidth, left + group.width);
    left += group.width + groupGap;
    rowHeight = Math.max(rowHeight, group.height);
  }
  const graphHeight = top + rowHeight;
  let view;
  let initialView;
  let sourceRequest = 0;
  let selected = null;
  let matches = null;
  let searchVersion = 0;
  let searchTimer;
  let composing = false;
  const graphGeneration = databaseGeneration;
  const labelElements = new Map();
  const pointers = new Map();
  let gesture = null;

  function updateView() {
    svg.setAttribute("viewBox", `${view.x} ${view.y} ${view.width} ${view.height}`);
    updateLabels();
  }

  function updateLabels() {
    const bounds = svg.getBoundingClientRect();
    if (!bounds.width || !bounds.height) return;
    const scale = bounds.width / view.width;
    for (const label of labelElements.values()) label.setAttribute("visibility", "hidden");
    if (view.width > initialView.width / 2) return;
    const placed = [];
    const headings = groups.map(group => {
      const x = (group.x + 16 - view.x) * scale;
      const y = (group.y + 25 - view.y) * bounds.height / view.height;
      const width = Array.from(group.name).reduce((sum, char) => sum + (char.charCodeAt(0) > 255 ? 16 : 10), 0) * scale;
      return {left: x - 3, right: x + width + 3, top: y - 16 * scale, bottom: y + 4 * scale};
    });
    const nodePoints = ordered.map(key => ({key, x: (positions.get(key).x - view.x) * scale,
      y: (positions.get(key).y - view.y) * bounds.height / view.height}));
    const selectedNeighbors = selected === null ? new Set() : neighbors.get(selected);
    const representatives = new Set(components.map(component => component[0]));
    for (let i = 0; i < Math.min(12, ordered.length); i++) representatives.add(ordered[Math.floor(i * ordered.length / 12)]);
    const priority = key => key === selected ? 0 : selectedNeighbors.has(key) ? 1 : representatives.has(key) ? 2 : 3;
    const keys = [...ordered].sort((a, b) => priority(a) - priority(b) || neighbors.get(b).size - neighbors.get(a).size);
    const maxLabels = 30;
    for (const key of keys) {
      if (placed.length >= maxLabels) break;
      if (matches !== null && !matches.has(key)) continue;
      const position = positions.get(key);
      const point = nodePoints.find(item => item.key === key);
      if (point.x < 0 || point.y < 0 || point.x > bounds.width || point.y > bounds.height) continue;
      const text = String(key);
      const label = labelElements.get(key);
      label.textContent = text;
      label.setAttribute("font-size", 12 / scale);
      const estimatedWidth = text.length * 7;
      const measuredWidth = typeof label.getComputedTextLength === "function" ? label.getComputedTextLength() * scale : 0;
      const width = Math.max(estimatedWidth, measuredWidth);
      const offset = Math.max(10, 6 * scale + 6);
      const offsets = [[offset, -7], [-width - offset, -7], [offset, 18], [-width - offset, 18],
        [offset, -25], [-width - offset, -25], [offset, 36], [-width - offset, 36]];
      for (const [dx, dy] of offsets) {
        const box = {left: point.x + dx - 3, right: point.x + dx + width + 3, top: point.y + dy - 12, bottom: point.y + dy + 3};
        const overlaps = other => box.left < other.right && box.right > other.left && box.top < other.bottom && box.bottom > other.top;
        if (box.left < 0 || box.right > bounds.width || box.top < 0 || box.bottom > bounds.height || placed.some(overlaps) || headings.some(overlaps)) continue;
        const radius = Math.max(5, 6 * scale);
        if (nodePoints.some(other => overlaps({left: other.x - radius, right: other.x + radius, top: other.y - radius, bottom: other.y + radius}))) continue;
        label.setAttribute("x", position.x + dx / scale);
        label.setAttribute("y", position.y + dy * view.height / bounds.height);
        label.setAttribute("visibility", "visible");
        placed.push(box);
        break;
      }
    }
  }

  function fit() {
    const bounds = svg.getBoundingClientRect();
    const aspect = bounds.width > 0 && bounds.height > 0 ? bounds.width / bounds.height : 1.5;
    const width = Math.max(graphWidth, graphHeight * aspect) * 1.15;
    const height = width / aspect;
    initialView = {x: (graphWidth - width) / 2, y: (graphHeight - height) / 2, width, height};
    view = {...initialView};
    updateView();
  }

  function zoom(factor, x, y) {
    const nextWidth = Math.min(initialView.width * 8, Math.max(initialView.width * 0.015, view.width * factor));
    const ratio = nextWidth / view.width;
    view.x += view.width * x * (1 - ratio);
    view.y += view.height * y * (1 - ratio);
    view.width *= ratio;
    view.height *= ratio;
    updateView();
  }

  function retentionStatus(score) {
    if (score < 0.10) return dbLabel("차기 정리 대상", "Prune candidate");
    if (score < 0.15) return dbLabel("임계값에 가까움", "Near threshold");
    return dbLabel("유지", "Retained");
  }

  function updateHighlight() {
    const adjacent = selected === null ? new Set() : neighbors.get(selected);
    for (const [nodeKey, node] of nodeElements) {
      let style = "";
      if (matches !== null) style = matches.has(nodeKey) ? "search-match" : "dimmed";
      else if (selected !== null) style = nodeKey === selected ? "selected" : adjacent.has(nodeKey) ? "adjacent" : "dimmed";
      node.setAttribute("class", `original-node ${style}`);
      node.setAttribute("aria-pressed", String(nodeKey === selected));
    }
    for (const {edge, line} of edgeElements) {
      let style = "";
      if (matches !== null) style = "dimmed";
      else if (selected !== null) style = edge.src === selected || edge.dst === selected ? "highlighted" : "dimmed";
      line.setAttribute("class", `original-edge ${style}`);
    }
    updateLabels();
  }

  function search() {
    const version = ++searchVersion;
    clearTimeout(searchTimer);
    const query = searchInput.value.trim();
    if (!query) {
      matches = null;
      searchStatus.textContent = "";
      updateHighlight();
      return;
    }
    matches = new Set();
    searchStatus.textContent = dbLabel("검색 중", "Searching");
    updateHighlight();
    searchTimer = setTimeout(async () => {
      try {
        const results = await operation("original_search", {query});
        if (version !== searchVersion || graphGeneration !== databaseGeneration || !state.token) return;
        matches = new Set(results.map(result => result.source).filter(id => records.has(id)));
        searchStatus.textContent = dbLabel("일치하는 원문", "Matching sources") + " · " + matches.size;
        updateHighlight();
      } catch (error) {
        if (version !== searchVersion || graphGeneration !== databaseGeneration || !state.token) return;
        searchStatus.textContent = t(error.message);
      }
    }, 250);
  }
  searchInput.addEventListener("input", event => { if (!composing && !event.isComposing) search(); });
  searchInput.addEventListener("compositionstart", () => { composing = true; ++searchVersion; clearTimeout(searchTimer); });
  searchInput.addEventListener("compositionend", () => { composing = false; search(); });

  function select(key) {
    if (!records.has(key)) return;
    selected = key;
    updateHighlight();
    const request = ++sourceRequest;
    const stats = records.get(key).retention;
    const summary = stats ? [
      element("strong", dbLabel("그래프 조회 시점 점수", "Score at graph load") + " " + stats.score.toFixed(5) + " · " + retentionStatus(stats.score)),
      element("p", dbLabel("마지막 사용 또는 생성 후 일수", "Days since use or creation") + " " + stats.days.toFixed(1)
        + " · " + dbLabel("사용 횟수", "Uses") + " " + stats.uses + "/" + stats.peak
        + " · " + dbLabel("작업 재개 연결 수", "Work resumption links") + " " + stats.degree
        + " · " + dbLabel("생성 후 턴", "Turns since creation") + " " + stats.age)
    ] : [];
    const body = element("section");
    const open = button(dbLabel("원문 열기", "Open source") + " #" + key, async () => {
      open.disabled = true;
      body.replaceChildren(element("p", dbLabel("원문 불러오는 중", "Loading source")));
      try {
        const [record] = await operation("source", {id: key});
        if (request !== sourceRequest) return;
        if (record) {
          body.replaceChildren(element("h4", dbLabel("질문", "Question")), element("p", record.prompt),
            element("h4", dbLabel("답변", "Answer")), element("pre", record.output));
        } else {
          body.replaceChildren(element("p", dbLabel("원문을 찾을 수 없습니다.", "Source unavailable.")));
          open.disabled = false;
        }
      } catch (error) {
        body.replaceChildren(element("p", t(error.message)));
        open.disabled = false;
      }
    });
    const inputs = edges.filter(edge => edge.dst === key && ["delivered", "cited"].includes(edge.relation));
    const reads = element("div");
    reads.append(element("strong", dbLabel("이 답변에 전달된 원문", "Sources delivered to this answer")));
    if (!inputs.length) reads.append(element("p", dbLabel("기록된 연결이 없습니다.", "No recorded links.")));
    for (const edge of inputs) {
      const label = "#" + edge.src + (edge.relation === "cited" ? dbLabel(" · 인용", " · cited") : "");
      reads.append(button(label, () => select(edge.src)));
    }
    source.replaceChildren(...summary, reads, open, body);
  }

  const defs = graphSvg("defs", {});
  const marker = graphSvg("marker", {id: "original-arrow", viewBox: "0 0 10 10", refX: 14, refY: 5,
    markerWidth: 5, markerHeight: 5, orient: "auto", markerUnits: "userSpaceOnUse"});
  marker.append(graphSvg("path", {d: "M0 0 L10 5 L0 10 Z"}));
  defs.append(marker);
  svg.append(defs);
  for (const group of groups) {
    const background = graphSvg("rect", {x: group.x, y: group.y, width: group.width, height: group.height,
      rx: 28, class: "original-bot-background"});
    svg.append(background);
    const name = graphSvg("text", {x: group.x + 16, y: group.y + 25, class: "original-bot-name"});
    name.textContent = group.name;
    svg.append(name);
  }
  for (const edge of edges) {
    const from = positions.get(edge.src), to = positions.get(edge.dst);
    const line = graphSvg("line", {x1: from.x, y1: from.y, x2: to.x, y2: to.y,
      class: "original-edge", "marker-end": "url(#original-arrow)"});
    if (edge.relation === "delivered") line.setAttribute("stroke-dasharray", "4 3");
    if (edge.relation === "cited") line.setAttribute("stroke-dasharray", "8 2");
    const title = graphSvg("title", {});
    title.textContent = `#${edge.src} → #${edge.dst} · ${graphRelation(edge)}`;
    line.append(title);
    svg.append(line);
    edgeElements.push({edge, line});
  }
  for (const key of ordered) {
    const position = positions.get(key);
    const node = graphSvg("g", {role: "button", tabindex: "0", "aria-label": records.get(key).title,
      "aria-pressed": "false", class: "original-node", "data-key": key});
    const stats = records.get(key).retention;
    if (stats) {
      node.setAttribute("style", "--retention-opacity:" + (0.35 + 0.65 * stats.score));
      node.setAttribute("data-retention", stats.score < 0.10 ? "candidate" : stats.score < 0.15 ? "near" : "normal");
    }
    node.append(graphSvg("circle", {cx: position.x, cy: position.y, r: 6}));
    const title = graphSvg("title", {});
    title.textContent = records.get(key).title;
    node.append(title);
    const label = graphSvg("text", {class: "original-label", visibility: "hidden", "pointer-events": "none"});
    node.append(label);
    labelElements.set(key, label);
    node.addEventListener("keydown", event => {
      if (event.key === "Enter" || event.key === " ") { event.preventDefault(); select(key); }
    });
    node.addEventListener("click", event => { if (event.detail === 0) select(key); });
    nodeElements.set(key, node);
    svg.append(node);
  }

  const point = event => {
    const bounds = svg.getBoundingClientRect();
    return {x: (event.clientX - bounds.left) / bounds.width, y: (event.clientY - bounds.top) / bounds.height};
  };
  svg.addEventListener("wheel", event => {
    event.preventDefault();
    const position = point(event);
    zoom(Math.exp(Math.max(-1, Math.min(1, event.deltaY * 0.002))), position.x, position.y);
  }, {passive: false});
  svg.addEventListener("pointerdown", event => {
    if (event.pointerType === "mouse" && event.button !== 0) return;
    event.preventDefault();
    svg.setPointerCapture(event.pointerId);
    pointers.set(event.pointerId, {x: event.clientX, y: event.clientY});
    if (pointers.size === 1) {
      const node = event.target.closest("[data-key]");
      gesture = {key: node ? Number(node.getAttribute("data-key")) : null, x: event.clientX, y: event.clientY, moved: false};
    } else {
      gesture.moved = true;
    }
  });
  svg.addEventListener("pointermove", event => {
    if (!pointers.has(event.pointerId)) return;
    const before = [...pointers.values()];
    pointers.set(event.pointerId, {x: event.clientX, y: event.clientY});
    const after = [...pointers.values()];
    const bounds = svg.getBoundingClientRect();
    if (Math.hypot(event.clientX - gesture.x, event.clientY - gesture.y) > 6) gesture.moved = true;
    if (after.length === 1) {
      if (!gesture.moved) return;
      view.x -= (after[0].x - before[0].x) * view.width / bounds.width;
      view.y -= (after[0].y - before[0].y) * view.height / bounds.height;
      updateView();
    } else if (after.length === 2) {
      const distance = points => Math.hypot(points[0].x - points[1].x, points[0].y - points[1].y);
      const center = points => ({x: (points[0].x + points[1].x) / 2, y: (points[0].y + points[1].y) / 2});
      const previous = center(before), current = center(after);
      view.x -= (current.x - previous.x) * view.width / bounds.width;
      view.y -= (current.y - previous.y) * view.height / bounds.height;
      if (distance(after) > 0) zoom(distance(before) / distance(after), (current.x - bounds.left) / bounds.width, (current.y - bounds.top) / bounds.height);
    }
  });
  const finish = (event, cancelled) => {
    if (!pointers.has(event.pointerId)) return;
    pointers.delete(event.pointerId);
    if (!cancelled && pointers.size === 0 && !gesture.moved && gesture.key !== null) select(gesture.key);
    if (pointers.size === 0) gesture = null;
  };
  svg.addEventListener("pointerup", event => finish(event, false));
  svg.addEventListener("pointercancel", event => finish(event, true));
  controls.append(searchLabel, button(dbLabel("전체 보기", "Fit all"), fit));
  drawing.append(svg);
  parent.append(controls, searchStatus, element("small", dbLabel(
    "원문 점수가 낮을수록 흐리게 표시됩니다. 주황 점선은 0.15 미만, 빨간 테두리는 차기 정리 후보(0.10 미만)입니다.",
    "Lower scores appear fainter. Dashed amber marks scores below 0.15. Red outlines mark prune candidates below 0.10."
  )), drawing, source);
  fit();
}

function renderMemoryGraph(parent, memories, relations, originals = false){
  const byKey = new Map(memories.map(memory => [memory.key, memory]));
  const edges = relations.filter(edge => byKey.has(edge.src) && byKey.has(edge.dst));
  parent.append(element("h3", (originals ? dbLabel("원문", "Sources") : dbLabel("기억", "Memories")) + " · " + memories.length));
  if (!memories.length) {
    parent.append(element("p", originals ? dbLabel("저장된 원문이 없습니다.", "No saved sources.") : dbLabel("저장된 기억이 없습니다.", "No saved memories.")));
    return;
  }

  // Keep connected memories close together and include every isolated memory.
  const neighbors = new Map(memories.map(memory => [memory.key, []]));
  for (const edge of edges) {
    neighbors.get(edge.src).push(edge.dst);
    neighbors.get(edge.dst).push(edge.src);
  }
  const ordered = [];
  const seen = new Set();
  for (const memory of memories) {
    if (seen.has(memory.key)) continue;
    const queue = [memory.key];
    seen.add(memory.key);
    for (let i = 0; i < queue.length; i++) {
      const key = queue[i];
      ordered.push(key);
      for (const next of neighbors.get(key)) {
        if (!seen.has(next)) { seen.add(next); queue.push(next); }
      }
    }
  }

  const controls = element("div", "", "graph-controls");
  const picker = element("select");
  picker.setAttribute("aria-label", originals ? dbLabel("원문 선택", "Select source") : dbLabel("기억 선택", "Select memory"));
  for (const memory of memories) {
    picker.add(new Option((memory.archived ? dbLabel("[보관] ", "[Archived] ") : "") +
      (memory.title || memory.key) + " · " + memory.key, memory.key));
  }
  controls.append(picker);
  const drawing = element("div", "", "graph-drawing");
  const info = element("section", "", "graph-info");
  const sources = element("section", "", "graph-source");
  const relationList = element("section", "", "graph-edges");
  const columns = graphMobile ? 1 : 3;
  const width = graphMobile ? 320 : 780;
  const height = Math.max(140, Math.ceil(ordered.length / columns) * 125 + 15);
  const svg = graphSvg("svg", {viewBox: "0 0 " + width + " " + height, role: "group",
    "aria-label": originals ? dbLabel("원문과 관계", "Sources and relationships") : dbLabel("모든 기억과 관계", "All memories and relationships")});
  const defs = graphSvg("defs", {});
  const marker = graphSvg("marker", {id: "graph-arrow", viewBox: "0 0 10 10", refX: 9, refY: 5,
    markerWidth: 7, markerHeight: 7, orient: "auto-start-reverse"});
  marker.append(graphSvg("path", {d: "M0 0 L10 5 L0 10 Z"}));
  defs.append(marker);
  svg.append(defs);
  const positions = new Map(ordered.map((key, index) =>
    [key, {x: graphMobile ? 160 : 130 + (index % columns) * 260,
      y: 70 + Math.floor(index / columns) * 125}]));
  const nodes = new Map();
  let sourceRequest = 0;

  async function showSource(id) {
    const request = ++sourceRequest;
    sources.replaceChildren(element("p", dbLabel("원문 불러오는 중", "Loading source")));
    try {
      const [record] = await operation("source", {id});
      if (request !== sourceRequest) return;
      sources.replaceChildren(element("h4", dbLabel("원문", "Source") + " #" + id));
      if (record) sources.append(element("small", record.topic + " · " + record.time + " UTC"),
        element("p", record.prompt), element("pre", record.output));
      else sources.append(element("p", dbLabel("원문을 찾을 수 없습니다.", "Source unavailable.")));
    } catch (error) {
      if (request === sourceRequest) sources.textContent = t(error.message);
    }
  }

  function select(key) {
    const memory = byKey.get(key);
    if (!memory) return;
    picker.value = String(key);
    sourceRequest++;
    sources.replaceChildren();
    for (const [nodeKey, node] of nodes) {
      node.setAttribute("aria-pressed", String(nodeKey === key));
      node.firstChild.setAttribute("class", nodeKey === key ? "focus" : "neighbor");
    }
    if (originals) {
      info.replaceChildren(element("h4", memory.title), element("p", memory.body));
      showSource(memory.source);
      return;
    }
    info.replaceChildren(element("h4", memory.title || memory.key),
      element("small", memory.kind + " · " + memory.key + (memory.archived ? dbLabel(" · 보관", " · Archived") : "")),
      element("pre", memory.body));
    if (memory.source != null) {
      info.append(button(dbLabel("근거 원문", "Source") + " #" + memory.source, () => showSource(memory.source)));
    }
    const history = element("details");
    history.append(element("summary", dbLabel("변경 이력", "Change history")));
    history.addEventListener("toggle", async () => {
      if (!history.open || history.childElementCount > 1) return;
      try {
        for (const row of await operation("memory_history", {key})) {
          history.append(element("p", row.updated + " UTC · " + row.title +
            (row.archived ? dbLabel(" · 보관", " · Archived") : "")), element("pre", row.body));
        }
      } catch (error) { history.append(element("p", t(error.message))); }
    });
    info.append(history);
  }

  for (const edge of edges) {
    const from = positions.get(edge.src), to = positions.get(edge.dst);
    const dx = to.x - from.x, dy = to.y - from.y;
    const scale = Math.max(Math.abs(dx) / 105, Math.abs(dy) / 22, 1);
    const x1 = from.x + dx / scale, y1 = from.y + dy / scale;
    const x2 = to.x - dx / scale, y2 = to.y - dy / scale;
    const midX = (x1 + x2) / 2;
    const midY = (y1 + y2) / 2;
    // Separate semantic links from the timeline when both join the same turns.
    const bend = originals && edge.relation === "resumes" ? 48 : 0;
    const controlX = midX + (Math.abs(dy) >= Math.abs(dx) ? bend : 0);
    const controlY = midY - (Math.abs(dy) < Math.abs(dx) ? bend : 0);
    const line = graphSvg("path", {d: `M${x1} ${y1} Q${controlX} ${controlY} ${x2} ${y2}`});
    if (!edge.derived) line.setAttribute("marker-end", "url(#graph-arrow)");
    svg.append(line);
    const label = graphSvg("text", {x: (midX + controlX) / 2, y: (midY + controlY) / 2 - 6, "text-anchor": "middle", class: "graph-edge-label"});
    label.textContent = originals ? graphRelation(edge) : edge.derived ? dbLabel("같은 원문", "Shared source") : edge.relation;
    svg.append(label);

    const row = element("div");
    const sourceName = byKey.get(edge.src).title || edge.src;
    const targetName = byKey.get(edge.dst).title || edge.dst;
    row.append(button(sourceName, () => select(edge.src)),
      element("small", (edge.derived ? "↔ " : "→ ") + label.textContent),
      button(targetName, () => select(edge.dst)));
    if (edge.source != null) row.append(button(dbLabel("근거", "Source") + " #" + edge.source, () => showSource(edge.source)));
    relationList.append(row);
  }

  for (const key of ordered) {
    const memory = byKey.get(key), position = positions.get(key);
    const node = graphSvg("g", {role: "button", tabindex: "0", "aria-label": memory.title + " · " + key,
      "aria-pressed": "false", class: "graph-node"});
    node.append(graphSvg("rect", {x: position.x - 105, y: position.y - 22, width: 210, height: 44, rx: 8}));
    const title = graphSvg("text", {x: position.x, y: position.y + 5, "text-anchor": "middle"});
    const name = (memory.archived ? dbLabel("[보관] ", "[Archived] ") : "") + (memory.title || key);
    title.textContent = Array.from(name).length > 19 ? Array.from(name).slice(0, 18).join("") + "…" : name;
    node.append(title);
    node.addEventListener("click", () => select(key));
    node.addEventListener("keydown", event => {
      if (event.key === "Enter" || event.key === " ") { event.preventDefault(); select(key); }
    });
    nodes.set(key, node);
    svg.append(node);
  }
  drawing.append(svg);
  picker.addEventListener("change", () => select(originals ? Number(picker.value) : picker.value));
  parent.append(controls, drawing, info, sources, relationList);
  select((memories.find(memory => !memory.archived) || memories[0]).key);
}

function renderMetrics(box,m){
  const l=dbLabel, fmt=n=>n==null?"—":n.toLocaleString(language);
  const previous=box.querySelector("select")?.value;
  const rate=box.querySelector("input")?.value;
  const u=m.usage;
  box.replaceChildren(element("h3",l("최근 30일 · 토큰 측정","Last 30 days · Token usage")),
    button(l("새로고침","Refresh"),()=>reloadDatabase()),
    element("small",l("탭을 보는 동안 1분마다 갱신","Updates every minute while viewing")),
    element("p",l("전체 완료 작업 중 측정","Measured completions")+" "+fmt(u.measured)+" / "+fmt(u.completed)),
    element("p",l("입력","Input")+" "+fmt(u.input)+" · "+l("캐시 입력","Cached input")+" "+fmt(u.cached)+" · "+l("출력","Output")+" "+fmt(u.output)),
    element("p",l("자동 정리된 원문 (집계 시작 후)","Sources pruned since tracking began")+" "+fmt(m.removed)),
    element("h3",l("메인 채팅 · 원문 토큰 추정","Main chat · Estimated source tokens")));
  if(!m.samples){
    box.append(element("p",l("원문 전달 기록이 있는 답변이 아직 없습니다.","No replies with recorded sources yet.")));
    return;
  }
  box.append(element("p",l("답변","Replies")+" "+fmt(m.samples)+" · "+l("인용 / 전달","Cited / delivered")+" "+
    fmt(m.cites)+" / "+fmt(m.pairs)+" ("+(100*m.cites/m.pairs).toFixed(1)+"%)"),
    element("p",l("최근 10개보다 오래된 원문을 받은 답변","Replies with sources older than the last 10 turns")+" "+fmt(m.older)+" · "+l("그중 인용","Citing them")+" "+fmt(m.old_cited)));
  const max=Math.max(1,m.tokens,...m.baseline);
  function bar(label,value){
    const line=element("div",label+" · "+fmt(value));
    const meter=element("meter");
    meter.max=max;meter.value=value;meter.setAttribute("aria-label",label);
    line.append(meter);box.append(line);
  }
  bar("Doom",m.tokens);
  m.windows.forEach((w,i)=>bar(l("최근 ","Last ")+w+l("개"," turns"),m.baseline[i]));
  const select=element("select");
  m.windows.forEach(w=>select.add(new Option(l("최근 ","Last ")+w+l("개"," turns"),w)));
  select.value=previous || "10";
  const label=element("label",l("비교 기준 ","Compare with "));label.append(select);
  const price=element("input");price.type="number";price.min="0";price.step="any";price.placeholder=l("선택 사항","Optional");
  price.value=rate || "";
  const unit=element("label",l("입력 100만 토큰당 USD ","USD per million input tokens "));unit.append(price);
  const result=element("strong");result.setAttribute("aria-live","polite");
  function calculate(){
    const baseline=m.baseline[select.selectedIndex], delta=baseline-m.tokens;
    const cost=price.value!==""&&price.validity.valid? " · $"+(Math.abs(delta)*price.valueAsNumber/1e6).toFixed(4):"";
    result.textContent=(delta<0?l("추가","Extra"):l("절감","Saved"))+" "+fmt(Math.abs(delta))+
      (baseline?" ("+(100*Math.abs(delta)/baseline).toFixed(1)+"%)":"")+cost;
  }
  select.onchange=price.oninput=calculate;calculate();
  box.append(label,unit,result,element("small",l(
    "보존된 질문·답변을 답변별 원문당 한 번씩 o200k_base로 계산합니다. 규칙, 도구, 반복 입력과 캐시 할인은 제외합니다. 비용은 입력한 단가 기준의 추정치입니다.",
    "Counts each retained source once per answer using o200k_base. Excludes rules, tools, repeat inputs and cache discounts. Cost uses your rate.")));
}
