"use strict";

const byId = (id) => document.getElementById(id);
const english = new Map(Object.entries({
  "보관함":"Library", "파일 종류":"File type", "전체 파일":"All files", "기타 파일":"Other files",
  "검색":"Search", "새로고침":"Refresh", "더 보기":"Show more", "다운로드":"Download",
  "파일이 없습니다.":"No files found.", "작업 중":"In progress", "불러오는 중…":"Loading…",
  "메뉴": "Menu",
  "로그인 상태 유지 (30일)": "Keep me signed in (30 days)",
  "복사": "Copy",
  "질문 복사": "Copy question",
  "답변 복사": "Copy answer",
  "복사했습니다.": "Copied.",
  "복사하지 못했습니다. 브라우저의 클립보드 권한을 확인하세요.": "Could not copy. Check your browser's clipboard permissions.",
  "둠 말투": "Doom reply style", "말투 저장됨": "Reply style saved",
  "친근한 반말로 짧게": "Casual, friendly and brief", "정중한 존댓말로 간결하게": "Polite and concise",
  "화면": "Screen", "Mac 화면": "Mac screen", "제어": "Control", "전체 화면": "Full screen",
  "다시 연결": "Reconnect", "잠금화면": "Lock screen", "Mac 계정": "Mac account", "암호": "Password", "연결": "Connect",
  "앱 전환": "Switch apps", "창 전환": "Switch windows", "전체 선택": "Select all",
  "이전 데스크탑": "Previous desktop", "다음 데스크탑": "Next desktop",
  "Mac에서 앞 글자 지우기": "Backspace on Mac",
  "위로 스크롤": "Scroll up", "아래로 스크롤": "Scroll down", "Mac에 입력": "Type on Mac", "입력": "Type",
  "호스트 권한으로 실행": "Run with host permissions",
  "기억·기록": "Memory and records",
  "대화 원문 검색": "Search conversations",
  "관제탑": "Control room",
  "현재 실행 중인 세션이 없습니다.": "No sessions are running.",
  "생각 중…": "Thinking\u2026",
  "답변 작성 중…": "Writing\u2026",
  "전송 중…": "Sending\u2026",
  "첨부 준비 중…": "Preparing attachments\u2026",
  "도구 실행 중": "Using tool",
  "첨부": "Attach",
  "첨부는 최대 4개, 합계 24 MiB까지 가능합니다.": "Choose up to 4 attachments, totaling at most 24 MiB.",
  "파일을 읽지 못했습니다.": "Could not read the file.",
  "이 브라우저에서 첨부를 열 수 없습니다.": "This browser could not decode the attachment.",
  "영상 길이를 확인할 수 없습니다.": "Could not determine the video duration.",
  "내용을 읽을 수 없는 파일은 원본을 저장하고 이름, 형식, 크기만 전달합니다.": "If a file cannot be read, Doom saves the original and sends only its name, type, and size.",
  "내용을 분석하지 못한 파일": "Files whose contents could not be analyzed",
  "첨부 파일을 처리하지 못했습니다": "Could not process the attachment",
  "유효한 PDF 파일이 아닙니다": "This is not a valid PDF file",
  "PDF 텍스트 추출기를 실행하지 못했습니다": "Could not start the PDF text extractor",
  "PDF 텍스트를 읽지 못했습니다": "Could not read PDF text",
  "PDF에서 텍스트를 읽지 못했습니다. 잠금 또는 스캔 PDF를 확인하세요": "Could not extract text from the PDF. Check whether it is locked or scanned.",
  "동영상은 대표 장면 3개로 전달됩니다.": "Videos are sent to Doom as three sampled frames.",
  "GPT 작업 공간": "GPT workspace",
  "사용량": "Usage",
  "계정 관리":"Accounts", "배정된 봇":"Assigned bots", "배정된 봇이 없습니다.":"No bots assigned.", "작업":"Action", "대화":"Chat", "기억 저장":"Save memory", "예약":"Schedule", "텍스트 파일 저장":"Save text file", "내용":"Content", "일반 계정 생성":"Create member",
  "로그아웃": "Log out",
  "Mac에서 계정을 설정한 뒤 로그인하세요.": "Set up an account on your Mac, then sign in.",
  "아이디": "Username",
  "비밀번호": "Password",
  "로그인": "Sign in",
  "아이디 또는 비밀번호를 확인하세요": "Check your username and password",
  "잠시 후 다시 시도하세요": "Please try again later",
  "Doom에 연결": "Connect to Doom",
  "Mac에서 Doom을 실행하면 표시되는 접근 토큰을 입력하세요.": "Enter the access token shown when Doom starts on your Mac.",
  "접근 토큰": "Access token",
  "연결": "Connect",
  "첫 Bot을 만들어 보세요": "Create your first bot",
  "역할과 작업 폴더를 지정하면 Bot마다 GPT 작업 창을 열 수 있습니다.": "Choose a role and working folder to open GPT workspaces for your bot.",
  "Bot 편집": "Edit bot",
  "배치": "Layout",
  "격자": "Grid",
  "좌우": "Side by side",
  "상하": "Stacked",
  "+ 작업 창": "+ Workspace",
  "작업 창을 추가해 GPT와 대화를 시작하세요.": "Open a workspace to start a conversation.",
  "닫은 작업 창": "Closed workspaces",
  "이름": "Name",
  "역할": "Role",
  "페르소나": "Persona",
  "Mac 작업 폴더": "Mac working folder",
  "Bot 삭제": "Delete bot",
  "취소": "Cancel", "선택":"Select", "표시된 항목 선택":"Select shown",
  "선택 해제":"Clear selection", "선택 삭제":"Delete selected", "삭제 중…":"Deleting…",
  "저장": "Save",
  "새 작업 창": "New workspace",
  "작업 이름": "Workspace name",
  "열기": "Open",
  "GPT 사용량": "GPT usage",
  "닫기": "Close",
  "UTC 날짜 기준 · 토큰을 확인한 요청만 합계에 포함합니다.": "Dates use UTC. Totals include only reported token counts.",
  "Doom 홈": "Doom home",
  "작업 창 배치": "Workspace layout",
  "작업 창": "Workspaces",
  "접근 토큰을 확인하세요.": "Check your access token.",
  "요청 실패": "Request failed",
  "다시 열기": "Reopen",
  "응답 생성 중": "Generating",
  "대기": "Ready",
  "Doom에게 메시지 보내기": "Message Doom",
  "GPT에 메시지 보내기": "Message GPT",
  "메시지": "message",
  "보내기": "Send",
  "격자 가로 경계 조절": "Adjust grid column width",
  "보낸 메시지가 여기에 표시됩니다.": "Your messages will appear here.",
  "새 Bot": "New bot",
  "Bot과 작업 창을 삭제할까요? DB에 보존한 원문은 계속 조회할 수 있습니다.": "Delete this bot and its workspaces? Preserved source records remain available in the DB.",
  "기록된 모델 요청이 없습니다.": "No model requests recorded.",
  "설정": "Settings",
  "검색어 확장 깊이": "Keyword expansion depth",
  "첫 기억 검색에서 근거가 부족할 때, 비슷한 표현으로 다시 찾을 수 있는 횟수입니다.": "How many times Doom may retry a memory search with a related expression.",
  "둠 본체 모델": "Doom model",
  "모델 관리":"Model library", "대화 모델 (LLM)":"Language models (LLM)", "작업용 AI 모델":"AI tools",
  "모델 등록 및 편집":"Add or edit a model", "모델 이름":"Model name", "종류":"Category",
  "이미지":"Image", "영상":"Video", "음성":"Audio", "분석":"Analysis", "기타":"Other",
  "사용법 또는 실행 경로":"Usage or executable path", "전용 서비스가 직접 응답":"Reply directly through a dedicated service",
  "전용 서비스 LLM 이름":"Dedicated service LLM name",
  "봇 모델 서비스의 Unix 소켓 경로":"Service Unix socket path",
  "봇에 전달할 실행 방법을 입력하세요. 등록만으로 모델이 설치되지는 않습니다.":"Enter usage instructions for the bot. Registration does not install a model.",
  "편집":"Edit", "삭제":"Delete", "삭제할까요?":"Delete?", "등록된 모델이 없습니다.":"No models registered.",
  "설정에서 작업용 모델을 등록하세요.":"Add AI tools in Settings.",
  "자동 선택": "Automatic",
  "저장했습니다.": "Saved.",
  "Codex 모델 목록을 불러오지 못했습니다.": "Could not load the Codex model catalog.",
  "Codex 기본 모델": "Codex default model",
  "알림 발신 키 발급·교체": "Issue or rotate notification key",
  "알림 발신 해제": "Revoke notification access",
  "알림 발신 키": "Notification key",
  "프로필 사진 선택": "Choose profile photo",
  "기본 사진으로": "Restore default",
  "프로필 사진은 20 MiB 이하로 선택하세요.": "Choose a profile photo up to 20 MiB.",
  "프로필 사진을 저장하지 못했습니다.": "Could not save the profile photo.",
  "프로필 사진을 불러오지 못했습니다.": "Could not load the profile photo.",
  "저장소 오류": "Database error",
  "항목을 찾을 수 없습니다": "Item not found",
  "서버가 다시 시작되었습니다": "The server restarted",
  "이름, 역할, 페르소나 길이를 확인하세요": "Check the name, role and persona lengths",
  "Mac에 있는 작업 폴더의 절대 경로를 입력하세요": "Enter the absolute path of a folder on your Mac",
  "진행 중인 응답이 있습니다": "A response is in progress",
  "Bot당 작업 창을 최대 16개까지 열 수 있습니다": "Each bot can have up to 16 open workspaces",
  "작업 이름은 1~100자로 입력하세요": "Enter a workspace name of 1 to 100 characters",
  "메시지는 1~12,000자로 입력하세요": "Enter a message of 1 to 12,000 characters",
  "작업 창을 다시 연 뒤 메시지를 보내세요": "Reopen this workspace to send a message",
  "이 작업 창에서 응답을 생성하고 있습니다": "This workspace is generating a response",
  "Codex 로그인 상태 확인 시간이 초과되었습니다": "Codex login check timed out",
  "Mac에서 Codex CLI 설치 및 경로를 확인하세요": "Check the Codex CLI installation and path on your Mac",
  "Mac에서 codex login으로 ChatGPT에 로그인하세요": "Run codex login on your Mac and sign in with ChatGPT",
  "Codex 실행에 실패했습니다": "Could not start Codex",
  "Codex 입력 연결 오류": "Could not open Codex input",
  "Codex 입력 전송 실패": "Could not send input to Codex",
  "Codex 출력 연결 오류": "Could not open Codex output",
  "Codex 출력 읽기 실패": "Could not read Codex output",
  "Codex JSONL 형식 오류": "Invalid Codex JSONL output",
  "Codex 작업 실패": "Codex task failed",
  "Codex 종료 상태 확인 실패": "Could not read Codex exit status",
  "Codex가 오류로 종료되었습니다. 로그인과 작업 폴더를 확인하세요": "Codex exited with an error. Check your login and working folder.",
  "Codex 완료 이벤트를 받지 못했습니다": "No completion event received from Codex",
  "응답 크기 제한을 초과했습니다": "Response size limit exceeded",
  "영상 재생": "Play video",
  "영상 불러오는 중…": "Loading video…",
  "재생할 수 없는 영상입니다. 원본을 다운로드하세요.": "Unable to play this video. Download the original file.",
  "새 출력 없음": "No new output",
  "작업 중단": "Stop task",
  "작업이 이미 끝났습니다": "This task has already finished",
  "사용자가 작업을 중단했습니다": "Task stopped by user",
  "출력을 저장하지 못했습니다": "Could not save the output"
}));
let language = localStorage.getItem("doom-language") === "en" ? "en" : "ko";
function t(text) {
  return language === "en" ? english.get(text) ?? text : text;
}

// Capture only the initial interface. User content is rendered later.
const labels = [];
const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
while (walker.nextNode()) {
  const node = walker.currentNode;
  const original = node.textContent;
  const key = original.trim();
  if (english.has(key)) labels.push(() => { node.textContent = original.replace(key, t(key)); });
}
for (const node of document.querySelectorAll("[aria-label]")) {
  const key = node.getAttribute("aria-label");
  if (english.has(key)) labels.push(() => node.setAttribute("aria-label", t(key)));
}
function applyLanguage() {
  document.documentElement.lang = language;
  byId("language").value = language;
  labels.forEach(update => update());
}
applyLanguage();
const headerMenuToggle = byId("header-menu-toggle");
const headerMenu = byId("header-menu");
const headerMenuClose = byId("header-menu-close");
const headerMenuBackdrop = byId("header-menu-backdrop");
function closeHeaderMenu(restoreFocus = false) {
  const wasOpen = headerMenuToggle.getAttribute("aria-expanded") === "true";
  headerMenuToggle.setAttribute("aria-expanded", "false");
  headerMenu.removeAttribute("role");
  headerMenu.removeAttribute("aria-modal");
  headerMenu.removeAttribute("aria-label");
  if (wasOpen && restoreFocus) headerMenuToggle.focus();
}
// A persistent desktop menu must release the mobile drawer's keyboard trap.
matchMedia("(min-width: 64rem)").addEventListener("change", () => {
  const focusedInMenu = headerMenu.contains(document.activeElement);
  closeHeaderMenu();
  if (focusedInMenu && !headerMenu.getClientRects().length) headerMenuToggle.focus();
});
headerMenuToggle.addEventListener("click", () => {
  if (headerMenuToggle.getAttribute("aria-expanded") === "true") {
    closeHeaderMenu(true);
  } else {
    headerMenu.setAttribute("role", "dialog");
    headerMenu.setAttribute("aria-modal", "true");
    headerMenu.setAttribute("aria-label", t("메뉴"));
    headerMenuToggle.setAttribute("aria-expanded", "true");
    headerMenuClose.focus();
  }
});
headerMenuClose.addEventListener("click", () => closeHeaderMenu(true));
headerMenuBackdrop.addEventListener("click", () => closeHeaderMenu(true));
headerMenu.addEventListener("click", event => {
  const button = event.target.closest("button");
  if (button && button !== headerMenuClose) closeHeaderMenu(true);
}, { capture: true });
document.addEventListener("keydown", event => {
  if (headerMenuToggle.getAttribute("aria-expanded") !== "true") return;
  if (event.key === "Escape") {
    event.preventDefault();
    closeHeaderMenu(true);
  } else if (event.key === "Tab") {
    const controls = [...headerMenu.querySelectorAll("button:not([hidden]):not(:disabled), select:not([hidden]):not(:disabled)")];
    const first = controls[0], last = controls[controls.length - 1];
    if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last.focus(); }
    else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first.focus(); }
  }
});
const state = {
  token: sessionStorage.getItem("doom-token") || localStorage.getItem("doom-token") || "",
  bots: [], bot: null, workspaces: [], active: null, panes: new Map(),
  generation: 0, polling: false, view:"doom", doom:null, towerData:[],
};

function element(tag, text = "", className = "") {
  const node = document.createElement(tag);
  node.textContent = text;
  node.className = className;
  return node;
}

function button(text, action) {
  const node = element("button", text);
  node.type = "button";
  node.addEventListener("click", action);
  return node;
}

function notice(text, id = "notice") {
  byId(id).textContent = t(text);
  byId(id).hidden = !text;
}

async function copyMessage(text) {
  let result;
  try {
    if (!navigator.clipboard?.writeText) throw new Error("Clipboard unavailable");
    await navigator.clipboard.writeText(text);
    result = "복사했습니다.";
  } catch {
    result = "복사하지 못했습니다. 브라우저의 클립보드 권한을 확인하세요.";
  }
  let feedback = byId("copy-feedback");
  if (!feedback) {
    feedback = element("div", "", "copy-feedback");
    feedback.id = "copy-feedback";
    feedback.setAttribute("role", "status");
    document.body.append(feedback);
  }
  feedback.textContent = t(result);
  feedback.hidden = false;
  clearTimeout(copyMessage.timer);
  copyMessage.timer = setTimeout(() => { feedback.hidden = true; }, 4000);
}

function addCopyButton(message, text, label) {
  if (!text) return message;
  const wrapper = element("div", "", message.classList.contains("user") ? "message-block user-block" : "message-block");
  const actions = element("div", "", "message-actions");
  const copy = button(t("복사"), () => copyMessage(text));
  copy.className = "copy-message";
  copy.dataset.copyLabel = label;
  copy.setAttribute("aria-label", t(label));
  actions.append(copy);
  wrapper.append(message, actions);
  return wrapper;
}

async function api(path, method = "GET", body) {
  const token = state.token;
  const response = await fetch("/api" + path, {
    method,
    headers: { Authorization: "Bearer " + token, ...(body && { "Content-Type": "application/json" }) },
    body: body ? JSON.stringify(body) : undefined,
  });
  if (response.status === 401 && token === state.token) {
    lock();
    throw new Error(t("아이디 또는 비밀번호를 확인하세요"));
  }
  if (!response.ok) {
    const data = await response.json().catch(() => null);
    throw new Error(data?.error || t("요청 실패") + " (" + response.status + ")");
  }
  return response.json();
}

let doomPhotoUrl;
let doomPhotoRequest;

function showDoomPhoto(photo) {
  const previous = doomPhotoUrl;
  doomPhotoUrl = photo ? URL.createObjectURL(new Blob(
    [Uint8Array.from(atob(photo), byte => byte.charCodeAt(0))], { type: "image/jpeg" }
  )) : undefined;
  const source = doomPhotoUrl || "/doom-face.svg";
  document.querySelectorAll("[data-doom-photo]").forEach(image => { image.src = source; });
  const icon = byId("doom-icon");
  icon.type = doomPhotoUrl ? "image/jpeg" : "image/svg+xml";
  icon.href = source;
  byId("doom-photo-reset").hidden = !doomPhotoUrl;
  if (previous) URL.revokeObjectURL(previous);
}

function disableDoomPhotoControls(disabled) {
  byId("doom-photo-select").disabled = disabled;
  byId("doom-photo-reset").disabled = disabled;
}

async function saveDoomPhoto(file) {
  if (doomPhotoRequest || !state.token || state.member) return;
  const request = doomPhotoRequest = {};
  disableDoomPhotoControls(true);
  notice("");
  try {
    const photo = file ? await prepareDoomPhoto(file) : "";
    if (doomPhotoRequest !== request) return;
    const result = await api("/doom-profile", "PUT", { photo });
    if (doomPhotoRequest === request) showDoomPhoto(result.photo);
  } catch (error) {
    if (doomPhotoRequest === request) notice(error.message || t("프로필 사진을 저장하지 못했습니다."));
  } finally {
    if (doomPhotoRequest === request) {
      doomPhotoRequest = undefined;
      disableDoomPhotoControls(false);
    }
  }
}

const doomPhotoFile = byId("doom-photo-file");
byId("doom-photo-select").onclick = () => doomPhotoFile.click();
byId("doom-photo-reset").onclick = () => saveDoomPhoto();
doomPhotoFile.onchange = () => {
  const file = doomPhotoFile.files[0];
  doomPhotoFile.value = "";
  if (file) saveDoomPhoto(file);
};

function lock() {
  window.closeMacScreen?.();
  byId("screen-toggle").hidden = true;
  closeHeaderMenu();
  clearVault();
  state.token = "";
  doomPhotoRequest = undefined;
  disableDoomPhotoControls(false);
  showDoomPhoto(null);
  window.resetNotifications?.();
  state.member=false; memberVersion++; byId("members-view").hidden=true; byId("accounts-button").hidden=true; byId("accounts-dialog").close(); byId("member-action").reset(); byId("member-history").replaceChildren();
  state.doom=null; state.towerData=[];
  byId("doom-pane").replaceChildren(); byId("tower-grid").replaceChildren();
  sessionStorage.removeItem("doom-token");
  localStorage.removeItem("doom-token");
  state.generation++;
  state.bot = null;
  state.active = null;
  state.panes.clear();
  state.workspaces = [];
  byId("panes").replaceChildren();
  for (const id of ["editor", "usage-dialog", "workspace-dialog","database-dialog"]) byId(id).close();
  for (const id of ["app", "main-tabs", "usage", "lock","database","original-search"]) byId(id).hidden = true;
  byId("login").hidden = false;
}

async function login(token, remember = localStorage.getItem("doom-token") === token) {
  state.token = token;
  const identity=await api("/me");
  if (state.token !== token) return;
  if (remember) {
    localStorage.setItem("doom-token", token);
    sessionStorage.removeItem("doom-token");
  } else {
    sessionStorage.setItem("doom-token", token);
    localStorage.removeItem("doom-token");
  }
  state.member=!identity.admin;
  window.refreshNotifications?.();
  if(state.member){
    byId("password").value=""; byId("login").hidden=true;
    byId("members-view").hidden=false; byId("lock").hidden=false;
    await refreshMember(); return;
  }
  byId("accounts-button").hidden=false;
  api("/display/available").then(available => {
    if (state.token === token) byId("screen-toggle").hidden = !available;
  }).catch(() => {});
  await loadBots();
  if (state.token !== token) return;
  try {
    const { photo } = await api("/doom-profile");
    if (state.token === token) showDoomPhoto(photo);
  } catch {
    if (state.token === token) notice(t("프로필 사진을 불러오지 못했습니다."));
  }
  if (state.token !== token) return;
  state.doom=createPane({id:-1,title:"Doom",running:false});
  state.doom.root.classList.add("active");
  byId("doom-pane").replaceChildren(state.doom.root);
  window.renderNotificationDraft?.();
  byId("password").value = "";
  byId("login").hidden = true;
  for (const id of ["app", "main-tabs", "usage", "lock","database","original-search"]) byId(id).hidden = false;
  switchView(addressView(), false);
}

async function loadBots(preferred = state.bot?.id) {
  state.bots = await api("/bots");
  if (state.doom) updateModelTargets(state.doom.target);
  const bot = state.bots.find((entry) => entry.id === preferred) || state.bots[0] || null;
  await selectBot(bot);
}

// iOS can shrink the visual viewport without changing dvh when the keyboard opens.
function fitBotKeyboard() {
  const view = byId("view-bots");
  const viewport = window.visualViewport;
  const typing = viewport && viewport.scale === 1 && viewport.height < innerHeight - 100
    && view.querySelector(".compose textarea:focus");
  view.classList.toggle("typing", Boolean(typing));
  if (typing) document.body.style.setProperty("--bot-height", viewport.height + "px");
  else document.body.style.removeProperty("--bot-height");
}
window.visualViewport?.addEventListener("resize", fitBotKeyboard);
byId("view-bots").addEventListener("focusin", fitBotKeyboard);
byId("view-bots").addEventListener("focusout", () => requestAnimationFrame(fitBotKeyboard));

const mainViews = ["doom", "bots", "tower", "vault", "settings"];
function addressView() {
  const view = location.hash.slice(1);
  return mainViews.includes(view) ? view : "doom";
}

window.addEventListener("hashchange", () => {
  if (state.doom && !state.member) switchView(addressView(), false);
});

function switchView(view, navigate = true) {
  if (navigate && location.hash !== "#" + view) history.pushState(null, "", "#" + view);
  if (state.view === "vault") clearVault();
  state.view=view;
  state.generation++;
  for(const name of mainViews){
    byId("view-"+name).hidden=name!==view;
    byId("tab-"+name).setAttribute("aria-pressed",String(view===name));
  }
  byId("view-"+view).querySelector("h1").focus();
  if(view==="bots") loadBots().catch(e=>notice(e.message));
  else if(view==="vault") loadVault();
  else if(view==="settings") loadDoomModel();
  else refresh();
}
for(const view of mainViews) byId("tab-"+view).addEventListener("click",()=>switchView(view));

function paintTower(rows){
  const grid=byId("tower-grid");
  const cards=new Map([...grid.children].map(card=>[card.dataset.id,card]));
  for(const row of rows){
    const id=String(row.id);
    let card=cards.get(id);
    if(!card){
      card=element("article","","tower-card");card.dataset.id=id;
      card.append(element("h2"),element("small"),element("p"),element("pre"));
      const consoleView=element("details","","session-console");
      consoleView.append(element("summary","CLI"),element("pre"));
      card.append(consoleView);
      grid.append(card);
    }
    cards.delete(id);
    const [title,status,prompt,output,consoleView]=card.children;
    title.textContent=row.topic===row.bot?row.bot:row.bot+" · "+row.topic;
    const job = row.parent ? "Doom #" + row.parent + " → #" + id : "#" + id;
    const progress = row.status === "queued" ? (language === "en" ? "Queued" : "대기 중") : activityLabel(row.activity,row.output);
    status.textContent = job + " · " + progress;
    prompt.textContent=row.prompt;
    output.hidden=!row.output;
    consoleView.firstChild.textContent=row.pid?"CLI · PID "+row.pid:"CLI";
    const log=consoleView.lastChild;
    const text=row.console||"";
    if(log.textContent!==text){
      const follow=log.scrollHeight-log.clientHeight-log.scrollTop<30;
      log.textContent=text;
      if(follow)log.scrollTop=log.scrollHeight;
    }
    if(output.textContent!==row.output){output.textContent=row.output;output.scrollTop=output.scrollHeight;}
  }
  for(const card of cards.values())card.remove();
  byId("tower-empty").hidden=rows.length>0;
}

function activityLabel(activity,output){
  if(activity) return t("도구 실행 중")+" · "+activity;
  return t(output?"답변 작성 중…":"생각 중…");
}

function quietLabel(idle) {
  const seconds=Math.floor((idle||0)/1000), minutes=Math.floor(seconds/60), rest=seconds%60;
  const elapsed=language==="en" ? `${minutes}m ${rest}s` : `${minutes}분 ${rest}초`;
  return t("새 출력 없음")+" · "+elapsed;
}

async function stopTurn(workspace, turn, control) {
  control.disabled=true;
  try {
    await api("/workspaces/"+workspace+"/turns/"+turn+"/stop", "POST");
    await refresh();
  } catch (error) {
    notice(error.message);
    control.disabled=false;
  }
}

async function selectBot(bot) {
  const sameBot = bot?.id === state.bot?.id;
  state.bot = bot;
  const generation = ++state.generation;
  if (!sameBot || !bot) {
    state.panes.clear();
    state.workspaces = [];
    state.active = null;
    byId("panes").replaceChildren();
  }
  byId("bot-tabs").replaceChildren(...state.bots.map((entry) => {
    const tab = button(entry.name, () => selectBot(entry).catch((error) => notice(error.message)));
    tab.setAttribute("aria-pressed", String(entry.id === bot?.id));
    return tab;
  }));
  byId("empty").hidden = Boolean(bot);
  byId("board").hidden = !bot;
  if (!bot) return;
  for (const id of ["edit-bot","new-workspace"]) byId(id).hidden = bot.id === -1;
  byId("board").classList.toggle("doom-board",bot.id === -1);
  byId("bot-name").textContent = bot.name;
  byId("bot-role").textContent = bot.role;
  const items = await api("/bots/" + bot.id + "/workspaces");
  if (generation !== state.generation) return;
  renderWorkspaces(items);
  await refresh();
}

function renderWorkspaces(items) {
  state.workspaces = items;
  const open = items.filter((item) => item.open);
  if (!open.some((item) => item.id === state.active)) {
    state.active = open[0]?.id || null;
  }

  const currentIds = new Set(open.map((item) => item.id));
  for (const [id, pane] of state.panes) {
    if (!currentIds.has(id)) {
      pane.root.remove();
      state.panes.delete(id);
    }
  }
  for (const item of open) {
    if (!state.panes.has(item.id)) {
      const pane = createPane(item);
      state.panes.set(item.id, pane);
      byId("panes").append(pane.root);
    }
    const pane = state.panes.get(item.id);
    pane.running = item.running;
    updatePaneStatus(pane);
  }
  updateLayout(false);
  updateMobileTabs();
  byId("no-workspaces").hidden = open.length !== 0;
  byId("new-workspace").disabled = open.length >= 16;

  const archived = items.filter((item) => !item.open);
  byId("archived").hidden = archived.length === 0;
  byId("archived-list").replaceChildren(...archived.map((item) =>
    button((language === "en" ? "Reopen " + item.title : item.title + " 다시 열기"), () => modifyWorkspace(item.id, "reopen"))));
}

function updateLayout(reset = true) {
  const layout = byId("layout").value;
  byId("panes").className = "panes " + (state.panes.size <= 1 ? "single" : layout);
  if (!reset) return;
  byId("panes").style.removeProperty("--split");
  for (const pane of state.panes.values()) {
    pane.root.style.removeProperty("width");
    pane.root.style.removeProperty("height");
  }
}

function updateMobileTabs() {
  const tabs = document.createDocumentFragment();
  for (const item of state.workspaces.filter((entry) => entry.open)) {
    const active = item.id === state.active;
    const pane = state.panes.get(item.id);
    const tab = button((pane.running ? "• " : "") + item.title, () => {
      state.active = item.id;
      updateMobileTabs();
      pane.messages.scrollTop = pane.messages.scrollHeight;
    });
    tab.setAttribute("aria-pressed", String(active));
    tabs.append(tab);
    pane.root.classList.toggle("active", active);
  }
  byId("mobile-workspaces").replaceChildren(tabs);
}

function updatePaneStatus(pane) {
  pane.status.textContent = pane.stalled ? quietLabel(pane.idle) : t(pane.running ? "응답 생성 중" : "대기");
  pane.send.disabled = (!pane.feedback && pane.running) || pane.sending;
  if(pane.feedback){
    pane.feedback.hidden=!pane.running && !pane.sending;
    pane.feedback.textContent=pane.sending?t(pane.preparing?"첨부 준비 중…":"전송 중…"):activityLabel(pane.activity,pane.hasOutput);
    pane.picker.disabled=pane.sending;
  }
}

function updateModelTargets(target) {
  const previous = target.value;
  target.replaceChildren(new Option(language==="en"?"Doom · Auto":"둠 · 자동",""));
  for (const bot of state.bots.filter(bot => bot.local_bot)) {
    target.add(new Option(bot.name, String(bot.id)));
  }
  target.value = previous;
  if (target.selectedIndex < 0) target.selectedIndex = 0;
  target.hidden = target.options.length === 1;
}

function createPane(item) {
  const root = element("article", "", "pane");
  const header = element("header", "", "pane-header");
  const status = element("span", "", "state");
  header.append(element("strong", item.title), status,
    button(t("닫기"), () => modifyWorkspace(item.id, "archive")));
  const messages = element("div", "", "messages");
  const form = element("form", "", "compose");
  const input = element("textarea");
  input.rows = 1;
  input.maxLength = 12000;
  input.required = true;
  input.placeholder = t(item.id===-1 ? "Doom에게 메시지 보내기" : "GPT에 메시지 보내기");
  input.setAttribute("aria-label", item.title + " " + t("메시지"));
  const send = element("button", t("보내기"), "primary");
  form.append(input, send);
  const doom=item.id===-1;
  let target;
  if(doom){
    target=element("select");
    target.setAttribute("aria-label",language==="en"?"Reply from":"응답 담당");
    updateModelTargets(target);
    header.insertBefore(target,status);
  }
  let files=[],picker,feedback,attached,attach;
  if(doom){
    input.required=false;
    const controls=element("div","","compose-controls");
    picker=element("input");picker.type="file";picker.multiple=true;
    picker.hidden=true;
    attach=button(t("첨부"),()=>picker.click());
    attached=element("div","","attached");
    feedback=element("div","","activity");feedback.setAttribute("role","status");
    feedback.hidden=true;
    const drawFiles=()=>{
      attached.replaceChildren(...files.map((file,index)=>button(file.name+" ×",()=>{
        if(pane.sending)return;
        files.splice(index,1);drawFiles();
      })));
      if(files.some(f=>mediaType(f)?.startsWith("video/")))attached.append(element("small",t("동영상은 대표 장면 3개로 전달됩니다.")));
      if(files.length)attached.append(element("small",t("내용을 읽을 수 없는 파일은 원본을 저장하고 이름, 형식, 크기만 전달합니다.")));
    };
    picker.addEventListener("change",()=>{
      const next=[...files,...picker.files];
      picker.value="";
      if(next.length>4 || next.reduce((n,f)=>n+f.size,0)>24*1024*1024){notice(t("첨부는 최대 4개, 합계 24 MiB까지 가능합니다."));return;}
      files=next;drawFiles();notice("");
    });
    if (/iPhone/i.test(navigator.userAgent)) {
      input.enterKeyHint = "enter";
    } else {
      input.addEventListener("keydown", e => {
        if (e.key !== "Enter" || e.shiftKey || e.isComposing || e.keyCode === 229) return;
        e.preventDefault();
        if (!e.repeat && !send.disabled) form.requestSubmit();
      });
    }
    controls.append(attach,input,send);
    form.classList.add("doom-compose");
    const notificationDraft = element("div", "", "notification-draft");
    notificationDraft.id = "doom-notification";
    notificationDraft.hidden = true;
    const alerts = element("div", "", "reply-alerts");
    alerts.setAttribute("aria-live", "polite");
    form.replaceChildren(alerts,feedback,attached,notificationDraft,picker,controls);
  }
  const separator = button("", () => {});
  separator.className = "separator";
  separator.setAttribute("aria-label", t("격자 가로 경계 조절"));
  const adjust = (percentage) => {
    const size = Math.max(25, Math.min(75, percentage));
    byId("panes").style.setProperty("--split", size + "%");
  };
  separator.addEventListener("pointerdown", (event) => {
    separator.setPointerCapture(event.pointerId);
  });
  separator.addEventListener("pointermove", (event) => {
    if (!separator.hasPointerCapture(event.pointerId)) return;
    const bounds = byId("panes").getBoundingClientRect();
    adjust((event.clientX - bounds.left) / bounds.width * 100);
  });
  separator.addEventListener("keydown", (event) => {
    if (!["ArrowLeft", "ArrowRight"].includes(event.key)) return;
    event.preventDefault();
    const current = parseFloat(byId("panes").style.getPropertyValue("--split")) || 50;
    adjust(current + (event.key === "ArrowRight" ? 3 : -3));
  });
  root.append(header, messages, form, separator);
  const pane = { target, transientTurns:[], lastTurn:0, root, messages, status, send, feedback, picker, attach, workspace: item.id, running: item.running, sending: false, signature: null };
  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    const prompt = input.value;
    const notificationId = doom ? window.notificationAttachment?.() : null;
    if (notificationId && !prompt.trim()) { window.notificationQuestionRequired(); return; }
    if ((!prompt.trim() && !files.length) || (!doom && pane.running) || pane.sending) return;
    const session = state.token;
    pane.sending = true; pane.preparing=files.length>0; input.readOnly=true;
    updatePaneStatus(pane);
    try {
      const attachments=[];
      for(const file of files) attachments.push(await prepareFile(file));
      pane.preparing=false;updatePaneStatus(pane);
      if (session !== state.token) return;
      const targetBot = Number(target?.value) || undefined;
      const previous = pane.transientTurns.filter(turn=>turn.bot===targetBot).slice(-3);
      const result = await api("/workspaces/" + item.id + "/turns", "POST", { prompt, language, attachments, previous_turn:doom ? pane.lastTurn : undefined, target_bot:targetBot, history_bot:targetBot, local_history:previous.map(turn=>({question:turn.question,answer:turn.output})), notification_id: notificationId });
      if (session !== state.token) return;
      window.clearNotificationAttachment?.(notificationId);
      if(typeof result.answer==="string"){
        pane.transientTurns.push({started_at:new Date().toISOString().slice(0,19).replace("T"," "), localKey:pane.transientTurns.length,bot:result.bot,after:pane.lastTurn,question:prompt,
          prompt:[prompt,...files.map(file=>file.name)].filter(Boolean).join("\n"),output:result.answer});
        if(target) target.value=String(result.bot);
        pane.signature=null;
        paintTurns(pane,pane.savedTurns || []);
        files=[];attached.replaceChildren();input.value="";notice("");
        return;
      }
      files=[];if(attached)attached.replaceChildren();
      input.value = "";
      pane.running = true;
      const unread = result.metadata_only || [];
      notice(unread.length ? t("내용을 분석하지 못한 파일") + " · " +
        unread.map(file=>file.name+" ("+file.mime+", "+file.size+" B)").join(", ") : "");
      await refresh();
    } catch (error) {
      notice(error.message);
    } finally {
      pane.sending = false; input.readOnly=false;
      updatePaneStatus(pane);
    }
  });
  return pane;
}

async function modifyWorkspace(id, action) {
  try {
    await api("/workspaces/" + id + "/" + action, "POST");
    if (action === "reopen") state.active = id;
    await selectBot(state.bot);
    notice("");
  } catch (error) {
    notice(error.message);
  }
}

function comparisonVisual(source, selected) {
  let spec;
  try { spec = JSON.parse(source); } catch { return null; }
  if (!spec || typeof spec.title !== "string" || !Array.isArray(spec.views) ||
      !spec.views.length || !spec.views.every(view => view && typeof view.label === "string" &&
        Array.isArray(view.rows) && view.rows.length && view.rows.every(row => row &&
          typeof row.label === "string" && (typeof row.value === "string" || Number.isFinite(row.value))))) return null;
  const card = element("section", "", "comparison-visual");
  const heading = element("label", spec.title);
  const select = element("select");
  spec.views.forEach((view, index) => select.add(new Option(view.label, String(index))));
  if (selected !== undefined && spec.views[selected]) select.value = selected;
  heading.append(select);
  const rows = element("dl");
  function draw() {
    const data = spec.views[Number(select.value)].rows;
    const numeric = data.every(row => Number.isFinite(row.value) && row.value >= 0);
    const max = numeric ? data.reduce((largest, row) => Math.max(largest, row.value), 0) : 0;
    rows.replaceChildren();
    for (const row of data) {
      const value = element("dd", String(row.value));
      if (numeric) {
        const bar = element("span", "", "comparison-bar");
        bar.style.width = (max ? row.value / max * 100 : 0) + "%";
        value.append(bar);
      }
      rows.append(element("dt", row.label), value);
    }
  }
  select.addEventListener("change", draw);
  draw();
  card.append(heading, rows);
  return card;
}

const viewerPorts = new WeakMap();
function viewerTheme(wrapper) {
  const style = getComputedStyle(wrapper);
  return ["--text", "--muted", "--accent", "--surface", "--line", "--recess"]
      .map(key => key + ":" + style.getPropertyValue(key)).join(";")
      + ";font-family:" + style.fontFamily + ";color-scheme:" + style.colorScheme;
}
matchMedia("(prefers-color-scheme: light)").addEventListener("change", () => {
  for (const frame of document.querySelectorAll(".inline-viewer iframe")) {
    viewerPorts.get(frame)?.postMessage(viewerTheme(frame.parentElement));
  }
});

function inlineViewer(html) {
  const wrapper = element("section", "", "inline-viewer");
  const frame = element("iframe");
  frame.title = language === "en" ? "Interactive visualization" : "대화형 시각화";
  frame.setAttribute("sandbox", "allow-scripts");
  frame.referrerPolicy = "no-referrer";
  frame.addEventListener("load", () => {
    const channel = new MessageChannel();
    channel.port1.onmessage = ({data}) => {
      if (Number.isFinite(data)) frame.style.height = Math.max(32, Math.min(8192, data)) + "px";
    };
    viewerPorts.set(frame, channel.port1);
    frame.contentWindow.postMessage({html, theme:viewerTheme(wrapper)}, "*", [channel.port2]);
  }, {once:true});
  frame.src = "/viewer.html";
  const controls = element("div", "", "viewer-tools");
  controls.append(button(language === "en" ? "Expand" : "확대", () => {
    if (document.fullscreenElement) document.exitFullscreen();
    else wrapper.requestFullscreen();
  }), button(language === "en" ? "Save" : "저장", () => {
    const url = URL.createObjectURL(new Blob([html], {type:"text/html"}));
    const link = element("a");
    link.href = url;
    link.download = "visualization.html";
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }));
  wrapper.append(frame, controls);
  return wrapper;
}

function renderMarkdown(source, turnId, selections, viewers = [], resolveImage) {
  let viewerIndex = 0;
  const root = element("div", "", "message markdown");
  function tableCells(line) {
    let text = line.trim();
    if (text.startsWith("|")) text = text.slice(1);
    if (text.endsWith("|") && !/(?:^|[^\\])(?:\\\\)*\\\|$/.test(text)) text = text.slice(0, -1);
    const cells = [];
    let cell = "", inCode = false;
    for (let i = 0; i < text.length; i++) {
      if (text[i] === "\\" && text[i + 1] === "|") { cell += "|"; i++; }
      else if (text[i] === "`") { inCode = !inCode; cell += text[i]; }
      else if (text[i] === "|" && !inCode) { cells.push(cell.trim()); cell = ""; }
      else cell += text[i];
    }
    cells.push(cell.trim());
    return cells;
  }
  function inline(parent, text) {
    const pattern = /(`[^`]+`|\*\*[^*]+\*\*|\*[^*]+\*|!?\[[^\]]*\]\([^)]+\))/g;
    let last = 0, match;
    while ((match = pattern.exec(text))) {
      parent.append(document.createTextNode(text.slice(last, match.index)));
      const part = match[0];
      if (part.startsWith("![")) {
        const cut = part.indexOf("](");
        const label = part.slice(2, cut);
        const path = part.slice(cut + 2, -1);
        parent.append(resolveImage?.(path, label) || document.createTextNode(part));
      } else if (part[0] === "`") parent.append(element("code", part.slice(1,-1)));
      else if (part.startsWith("**")) parent.append(element("strong", part.slice(2,-2)));
      else if (part[0] === "*") parent.append(element("em", part.slice(1,-1)));
      else {
        const cut = part.indexOf("]("); const label = part.slice(1,cut), url = part.slice(cut+2,-1);
        try { const parsed = new URL(url); if (!["http:","https:","mailto:"].includes(parsed.protocol)) throw new Error();
          const a = element("a",label); a.href = parsed.href; a.target = "_blank"; a.rel = "noopener noreferrer"; parent.append(a);
        } catch { parent.append(document.createTextNode(part)); }
      }
      last = pattern.lastIndex;
    }
    parent.append(document.createTextNode(text.slice(last)));
  }
  const lines = source.replace(/\r\n?/g,"\n").split("\n");
  for (let i=0; i<lines.length;) {
    const line=lines[i];
    if (/^\s*```/.test(line)) {
      i++; const code=[]; while (i<lines.length && !/^\s*```/.test(lines[i])) code.push(lines[i++]);
      const closed = i < lines.length;
      if (closed) i++;
      if (closed && line.trim() === "```doom-visual") {
        const key = String(turnId) + "/" + i;
        const card = comparisonVisual(code.join("\n"), selections?.get(key));
        if (card) {
          card.dataset.visualKey = key;
          root.append(card);
          continue;
        }
      }
      const pre=element("pre"); pre.append(element("code",code.join("\n"))); root.append(pre); continue;
    }
    if (line.trim() === "[[viewer]]" && viewers[viewerIndex]) {
      root.append(inlineViewer(viewers[viewerIndex++]));
      i++;
      continue;
    }
    if (!line.trim()) { i++; continue; }
    if (line.includes("|") && i + 1 < lines.length) {
      const headings = tableCells(line);
      const separators = tableCells(lines[i + 1]);
      if (headings.length === separators.length && separators.every(cell => /^:?-{3,}:?$/.test(cell))) {
        const wrapper = element("div", "", "table-scroll");
        wrapper.tabIndex = 0;
        wrapper.setAttribute("role", "region");
        wrapper.setAttribute("aria-label", language === "en" ? "Scrollable table" : "가로로 스크롤할 수 있는 표");
        const table = element("table"), head = element("thead"), header = element("tr"), body = element("tbody");
        const alignments = separators.map(cell => cell.startsWith(":") && cell.endsWith(":") ? "center" : cell.endsWith(":") ? "right" : "left");
        function addCells(row, cells, tag) {
          headings.forEach((_, index) => {
            const node = element(tag);
            node.className = "align-" + alignments[index];
            if (tag === "th") node.scope = "col";
            inline(node, cells[index] || "");
            row.append(node);
          });
        }
        addCells(header, headings, "th"); head.append(header); i += 2;
        while (i < lines.length && lines[i].trim() && lines[i].includes("|")) {
          const row = element("tr");
          addCells(row, tableCells(lines[i]), "td"); body.append(row); i++;
        }
        table.append(head, body); wrapper.append(table); root.append(wrapper); continue;
      }
    }
    const heading=line.match(/^(#{1,6})\s+(.+)$/);
    if (heading) { const node=element("h"+heading[1].length); inline(node,heading[2]); root.append(node); i++; continue; }
    const list=line.match(/^\s*([-*+] |\d+\. )/);
    if (list) { const ordered=/\d/.test(list[1][0]), ul=element(ordered?"ol":"ul");
      if (ordered) ul.start = Number.parseInt(list[1], 10);
      while (i<lines.length) { const m=lines[i].match(/^\s*([-*+] |\d+\. )(.*)$/); if (!m || /\d/.test(m[1][0])!==ordered) break; const li=element("li"); inline(li,m[2]); ul.append(li); i++; } root.append(ul); continue; }
    if (/^>\s?/.test(line)) { const quote=element("blockquote"); inline(quote,line.replace(/^>\s?/,"")); root.append(quote); i++; continue; }
    const p=element("p"); inline(p,line); root.append(p); i++;
  }
  return root;
}

function botReports(turn, key) {
  const panel = element("details", "", "bot-reports");
  panel.dataset.reportKey = key;
  const local = turn.localKey !== undefined;
  const count = local ? 1 : turn.report_count;
  const label = language === "en" ? "Original bot replies" : "봇 원문";
  const name = local && state.bots.find(bot => bot.id === turn.bot)?.name;
  const summary = element("summary", name ? name + " · " + label : label + " (" + count + ")");
  const content = element("div");
  panel.append(summary, content);
  let loaded = false;
  panel.addEventListener("toggle", async () => {
    if (!panel.open || loaded) return;
    loaded = true;
    content.textContent = language === "en" ? "Loading…" : "불러오는 중…";
    try {
      const reports = local ? [{output:turn.output}] : await api("/doom/turns/" + turn.id + "/reports");
      content.replaceChildren();
      if (!reports.length) content.textContent = language === "en" ? "No replies available." : "저장된 원문이 없어.";
      for (const report of reports) {
        const section = element("section");
        if (!local) section.append(element("strong", report.name + " · #" + report.id));
        if (report.output) section.append(element("div", report.output));
        if (report.error) section.append(element("div", report.error, "error"));
        if (!report.output && !report.error) section.append(element("div", t(report.status)));
        content.append(section);
      }
    } catch (error) {
      loaded = false;
      content.textContent = error.message;
    }
  });
  return panel;
}

function showReplyAlerts(pane) {
  const bar = pane.root.querySelector(".reply-alerts");
  if (!bar) return;
  const count = pane.unreadReplies?.size || 0;
  const label = count
    ? (language === "en" ? "New replies" : "새 답변") + " (" + count + ") ↓"
    : (language === "en" ? "Latest ↓" : "최신 대화 ↓");
  if (!count && !pane.backToLatest) {
    bar.replaceChildren();
    return;
  }
  if (bar.textContent === label) return;
  const latest = button(label, () => {
    const first = pane.unreadReplies.values().next().value;
    const target = first && pane.messages.querySelector('[data-answer="' + first + '"]');
    pane.unreadReplies.clear();
    pane.backToLatest = Boolean(target);
    showReplyAlerts(pane);
    if (target) target.scrollIntoView({block:"start"});
    else pane.messages.scrollTop = pane.messages.scrollHeight;
  });
  latest.className = "reply-jump";
  bar.replaceChildren(latest);
}

function paintTurns(pane, turns) {
  const previous = pane.savedTurns;
  pane.savedTurns=turns;
  pane.lastTurn=turns.at(-1)?.id || 0;
  turns=[...turns,...pane.transientTurns].sort((a,b)=>(a.id ?? a.after)-(b.id ?? b.after));
  const signature = JSON.stringify(turns);
  if (signature === pane.signature) return false;
  const follow = !previous || pane.messages.scrollHeight - pane.messages.scrollTop - pane.messages.clientHeight < 80;
  const doom = pane.workspace === -1;
  const events = [];
  if (doom) {
    pane.unreadReplies ??= new Set();
    if (follow) pane.unreadReplies.clear();
    if (!pane.trackScroll) {
      pane.trackScroll = () => {
        const box = pane.messages;
        if (box.scrollHeight - box.scrollTop - box.clientHeight < 10) {
          pane.unreadReplies.clear();
          pane.backToLatest = false;
          showReplyAlerts(pane);
        }
      };
      pane.messages.addEventListener("scroll", pane.trackScroll);
    }
  }
  const scroll = pane.messages.scrollTop;
  const top = pane.messages.getBoundingClientRect().top;
  const anchor = !follow && Array.from(pane.messages.children).find(node => node.getBoundingClientRect().bottom > top);
  const anchorKey = anchor?.dataset?.answer || anchor?.dataset?.question;
  const anchorOffset = anchorKey && anchor.getBoundingClientRect().top;
  pane.signature = signature;
  const prior = pane.running;
  const current=turns.find(turn=>turn.status==="running");
  pane.running=Boolean(current);pane.activity=current?.activity;pane.hasOutput=Boolean(current?.output);pane.stalled=Boolean(current?.stalled);pane.idle=current?.idle_ms;
  updatePaneStatus(pane);
  const fragment = document.createDocumentFragment();
  if (!turns.length) fragment.append(element("p", t("보낸 메시지가 여기에 표시됩니다.")));
  const previousReports = new Map(Array.from(pane.messages.querySelectorAll("[data-report-key]"),
    node => [node.dataset.reportKey, node]));
  const previousVideos = new Map(Array.from(pane.messages.querySelectorAll("[data-chat-video]"),
    node => [node.dataset.chatVideo, node]));
  function fileWithPlayer(file, download) {
    const type = attachmentVideoType(file);
    if (!type) return download;
    const player = previousVideos.get(String(file.id)) || chatVideo(file, type);
    player.localize();
    const wrapper = element("div", "", "video-attachment");
    wrapper.append(player, download);
    return wrapper;
  }
  const previousImages = new Map(Array.from(pane.messages.querySelectorAll("[data-chat-image]"),
    node => [node.dataset.chatImage, node]));
  const selections = new Map(Array.from(pane.messages.querySelectorAll("[data-visual-key]"),
    card => [card.dataset.visualKey, card.querySelector("select").value]));
  for (const turn of turns) {
    function imageFor(kind, file, label, original, preview, download) {
      const key = JSON.stringify([language, turn.id, kind, file.id, label]);
      return previousImages.get(key) || chatImage(key, label, original, preview, download);
    }
    const user=element("div", turn.prompt, "message user");
    for (const file of turn.attachments || []) {
      const download = button(file.name, () => downloadFile(file));
      const path = attachmentImagePath(file);
      user.append(path ? imageFor("upload", file, file.name, path, path, download) : fileWithPlayer(file, download));
    }
    const question = addCopyButton(user, turn.prompt, "질문 복사");
    if (turn.id) question.dataset.question = turn.id;
    const questionGroup = document.createDocumentFragment();
    questionGroup.append(question);
    if(pane.feedback && turn.status==="running") questionGroup.append(element("small","#"+turn.id+" · "+activityLabel(turn.activity,turn.output),"state"));
    if(turn.stalled){
      const warning=element("div",quietLabel(turn.idle_ms),"message error stalled");
      warning.setAttribute("role","status");
      warning.append(" ",button(t("작업 중단"),event=>stopTurn(pane.workspace,turn.id,event.currentTarget)));
      questionGroup.append(warning);
    }
    if(turn.status==="queued")questionGroup.append(element("small",language==="en"?"Waiting for an earlier task":"앞선 작업이 끝나기를 기다리는 중","state"));
    const answerGroup = document.createDocumentFragment();
    if (turn.localKey === undefined && (turn.output || turn.images?.length || turn.reply_files?.length)) {
      const replyFiles = turn.reply_files || [];
      const placed = new Set();
      function renderReplyFile(file, label = file.name) {
        const action = language === "en" ? "Download" : "다운로드";
        const size = file.size >= 1048576 ? (file.size/1048576).toFixed(1)+" MB" : Math.ceil(file.size/1024)+" KB";
        const download = button(action + " · " + file.name + " (" + size + ")", () => downloadFile(file));
        download.className = "reply-download";
        const path = attachmentImagePath(file);
        return path ? imageFor("reply", file, label, path, path, download) : fileWithPlayer(file, download);
      }
      function resolveImage(path, label) {
        if (!path.startsWith("/") || path.startsWith("//")) return null;
        const name = path.split("/").pop();
        const file = replyFiles.find(item => item.name === name && !placed.has(item.id) && attachmentImagePath(item));
        if (!file) return null;
        placed.add(file.id);
        return renderReplyFile(file, label || file.name);
      }
      const message = renderMarkdown(turn.output || "", turn.id, selections, turn.viewers, resolveImage);
      for (const file of turn.images || []) {
        const label = language === "en" ? "Generated image" : "생성한 이미지";
        const path = "/api/generated-images/" + file.id;
        const name = "doom-" + file.id + "." + file.mime.split("/")[1];
        const download = button(language === "en" ? "Download original" : "원본 다운로드",
          () => downloadFile({name}, path));
        message.append(imageFor("generated", file, label, path, path + "/preview", download));
      }
      for (const file of replyFiles) {
        if (!placed.has(file.id)) message.append(renderReplyFile(file));
      }
      const reply = addCopyButton(message, turn.output, "답변 복사");
      if (pane.workspace === -1) {
        const avatar = element("img", "", "doom-reply-face");
        avatar.dataset.doomPhoto = "";
        avatar.src = doomPhotoUrl || "/doom-face.svg";
        avatar.alt = "";
        const row = element("div", "", "doom-reply");
        const author = element("div", "", "reply-author");
        author.append(avatar, element("strong", "Doom"));
        row.dataset.answer = turn.id;
        row.append(author, reply);
        answerGroup.append(row);
      } else {
        answerGroup.append(reply);
      }
    }
    if (turn.error) {
      const error = element("div", t(turn.error), "message error");
      error.dataset.answer = turn.id;
      answerGroup.append(error);
    }
    if (pane.workspace === -1 && (turn.report_count || turn.localKey !== undefined)) {
      const key = language + ":" + (turn.id ?? "local-" + turn.localKey);
      answerGroup.append(previousReports.get(key) || botReports(turn, key));
    }
    if (!doom) {
      fragment.append(questionGroup, answerGroup);
      continue;
    }
    events.push({time:turn.started_at, node:questionGroup, turn});
    if (answerGroup.childElementCount) {
      events.push({time:turn.finished_at || turn.started_at, node:answerGroup, turn, answer:true, question});
    }
  }
  if (doom) {
    // SQLite records seconds. Place questions first when timestamps match.
    events.sort((a,b) => a.time.localeCompare(b.time) || Number(!!a.answer) - Number(!!b.answer));
    const completed = new Set((previous || []).filter(turn => turn.finished_at).map(turn => turn.id));
    let lastQuestion;
    for (const event of events) {
      const {turn, node, question} = event;
      if (!event.answer) {
        lastQuestion = turn;
      } else if (turn.finished_at) {
        if (!follow && !completed.has(turn.id)) pane.unreadReplies.add(turn.id);
        if (lastQuestion !== turn) {
          const title = turn.prompt.trim() || turn.attachments?.[0]?.name || "#" + turn.id;
          const quote = button("↪ " + title, () => {
            pane.backToLatest = true;
            showReplyAlerts(pane);
            question.tabIndex = -1;
            question.focus({preventScroll:true});
            question.scrollIntoView({block:"start"});
          });
          quote.className = "reply-quote";
          quote.setAttribute("aria-label", (language === "en" ? "Go to question: " : "원래 질문으로 이동: ") + title);
          const author = node.querySelector(".reply-author");
          if (author) author.after(quote);
          else node.prepend(quote);
        }
      }
      if (event.answer) lastQuestion = null;
      fragment.append(node);
    }
  }
  for (const turn of turns) {
    for (const request of turn.questions || []) {
      const panel = element("div", "", "message");
      panel.setAttribute("role", "status");
      const label = language === "en" ? "Doom needs your input" : "둠이 확인할 게 있어";
      const reply = button(language === "en" ? "Reply" : "답변하기", () => {
        const input = pane.root.querySelector("textarea");
        input.value = "/reply " + request.turn + " " + input.value.replace(/^\/reply \d+ /, "");
        input.focus();
        input.setSelectionRange(input.value.length, input.value.length);
      });
      panel.append(element("strong", label + " · " + request.name + " #" + request.turn),
        element("div", request.question), reply);
      fragment.append(panel);
    }
  }
  pane.messages.replaceChildren(fragment);
  if (doom) showReplyAlerts(pane);
  const replacement = anchorKey && pane.messages.querySelector(
    (anchor.dataset.answer ? "[data-answer=" : "[data-question=") + '"' + anchorKey + '"]');
  if (replacement) {
    pane.messages.scrollTop += replacement.getBoundingClientRect().top - anchorOffset;
  } else {
    pane.messages.scrollTop = follow ? pane.messages.scrollHeight : scroll;
  }
  return prior !== pane.running;
}

async function refresh() {
  if (state.member) { await refreshMember(); return; }
  if (state.view==="vault" || state.view==="settings" || !state.token || state.polling || document.hidden) return;
  state.polling = true;
  const panes = state.view==="doom" && state.doom ? [[-1,state.doom]] : [...state.panes.entries()].filter(([id]) => id === state.active || !matchMedia("(max-width: 700px)").matches);
  const generation = state.generation;
  try {
    if(state.view==="tower"){
      const rows=await api("/running");
      if(state.generation===generation){state.towerData=rows;paintTower(rows);}
      return;
    }
    const changes = await Promise.all(panes.map(async ([id, pane]) => {
      const turns = await api("/workspaces/" + id + "/turns");
      return generation === state.generation && paintTurns(pane, turns);
    }));
    if (state.view==="bots" && changes.some(Boolean)) updateMobileTabs();
  } catch (error) {
    notice(error.message);
  } finally {
    state.polling = false;
  }
}

let editorLoad = 0;
let settingsLoad = 0;
function modelOptions(select, options, current, fallback) {
  select.replaceChildren(new Option(t(fallback), ""));
  for (const {label, value} of options) select.add(new Option(label, value));
  if (current && !options.some(item => item.value === current)) select.add(new Option(current, current));
  select.value = current || "";
}

const toneForm = byId("doom-tone-form");
async function loadDoomTone() {
  const token = state.token;
  const input = toneForm.elements.tone;
  const button = toneForm.querySelector("button");
  const status = toneForm.querySelector("[role=status]");
  input.disabled = button.disabled = true;
  status.textContent = "";
  byId("doom-tones").replaceChildren(...["친근한 반말로 짧게", "정중한 존댓말로 간결하게"].map(label => {
    const option = document.createElement("option");
    option.value = t(label);
    return option;
  }));
  try {
    const {tone} = await api("/settings/tone");
    if (token !== state.token) return;
    input.value = tone;
    input.disabled = button.disabled = false;
  } catch (error) { status.textContent = error.message; }
}
byId("language").addEventListener("change", () => {
  if (!byId("view-settings").hidden) loadDoomTone();
});
toneForm.onsubmit = async event => {
  event.preventDefault();
  const status = toneForm.querySelector("[role=status]");
  try {
    await api("/settings/tone", "PUT", {tone: toneForm.elements.tone.value});
    status.textContent = t("말투 저장됨");
  } catch (error) { status.textContent = error.message; }
};
const toolForm = byId("tool-form");
const toolDetails = byId("tool-details");
const toolStatus = byId("tool-status");
const toolChoices = byId("tool-choices");
const kindLabel = kind => Array.from(toolForm.elements.kind.options).find(o => o.value === kind)?.text || kind;
let library = [];
function showTools(tools) {
  library = tools;
  const list = byId("tool-list");
  list.replaceChildren();
  if (!tools.length) list.textContent = t("등록된 모델이 없습니다.");
  for (const tool of tools) {
    const row = element("article");
    const info = element("div");
    const names = state.bots.filter(bot => tool.bots.includes(bot.id)).map(bot => bot.name);
    info.append(element("strong", tool.name), element("small", [kindLabel(tool.kind), ...names].join(" · ")));
    const edit = button(t("편집"), () => {
      toolForm.dataset.id = tool.id;
      for (const key of ["name","usage","kind"]) toolForm.elements.namedItem(key).value = tool[key];
      toolDetails.open = true;
      toolForm.elements.namedItem("name").focus();
    });
    const remove = button(t("삭제"), async () => {
      if (!confirm(tool.name + " · " + t("삭제할까요?"))) return;
      try {
        showTools(await api("/ai-tools/" + tool.id, "DELETE"));
        if (Number(toolForm.dataset.id) === tool.id) toolForm.reset();
        toolStatus.textContent = "";
      } catch (error) { toolStatus.textContent = error.message; }
    });
    remove.disabled = tool.bots.length > 0;
    row.append(info, edit, remove);
    list.append(row);
  }
}
toolForm.onreset = () => {
  delete toolForm.dataset.id;
  toolDetails.open = false;
};
toolForm.onsubmit = async event => {
  event.preventDefault();
  const data = Object.fromEntries(new FormData(toolForm));
  if (toolForm.dataset.id) data.id = Number(toolForm.dataset.id);
  try {
    showTools(await api("/ai-tools", "POST", data));
    toolForm.reset();
    toolStatus.textContent = t("저장했습니다.");
  } catch (error) { toolStatus.textContent = error.message; }
};
async function loadChoices(bot, load) {
  toolChoices.replaceChildren();
  delete toolChoices.dataset.ready;
  try {
    const tools = await api("/ai-tools");
    if (load !== editorLoad) return;
    if (!tools.length) toolChoices.textContent = t("설정에서 작업용 모델을 등록하세요.");
    for (const tool of tools) {
      const label = element("label");
      const checkbox = element("input");
      checkbox.type = "checkbox";
      checkbox.value = tool.id;
      checkbox.checked = tool.bots.includes(bot?.id);
      label.append(checkbox, element("span", kindLabel(tool.kind) + " · " + tool.name));
      toolChoices.append(label);
    }
    toolChoices.dataset.ready = "yes";
  } catch (error) {
    if (load === editorLoad) toolChoices.textContent = error.message;
  }
}

async function loadDoomModel() {
  loadDoomTone();
  const load = ++settingsLoad;
  toolStatus.textContent = "";
  byId("llm-list").replaceChildren();
  api("/ai-tools").then(tools => {
    if (load === settingsLoad) showTools(tools);
  }).catch(error => { if (load === settingsLoad) toolStatus.textContent = error.message; });
  const form = byId("doom-model-form");
  const status = byId("doom-model-status");
  const button = form.querySelector("button");
  button.disabled = form.elements.search_depth.disabled = form.elements.model.disabled = true;
  status.textContent = "";
  try {
    const [settings, catalog] = await Promise.all([api("/settings/model"), api("/models")]);
    if (load !== settingsLoad) return;
    form.elements.search_depth.value = String(settings.search_depth);
    const dedicated = state.bots.filter(bot => bot.local_bot && bot.model);
    byId("llm-list").replaceChildren(...catalog.options.map(option => {
      const names = state.bots.filter(bot => bot.model === option.value && !bot.local_bot).map(bot => bot.name);
      if (settings.model === option.value) names.unshift("Doom");
      return element("div", [option.label, ...names].join(" · "));
    }), ...dedicated.map(bot => element("div", [bot.model, bot.name].join(" · "))));
    modelOptions(form.elements.model, catalog.options, settings.model, "Codex 기본 모델");
    button.disabled = form.elements.search_depth.disabled = form.elements.model.disabled = false;
    if (!catalog.codex_available) status.textContent = t("Codex 모델 목록을 불러오지 못했습니다.");
  } catch (error) {
    if (load === settingsLoad) status.textContent = error.message;
  }
}

byId("doom-model-form").onsubmit = async event => {
  event.preventDefault();
  const form = event.target;
  const button = form.querySelector("button");
  button.disabled = true;
  try {
    await api("/settings/model", "PUT", {model: form.elements.model.value, search_depth: Number(form.elements.search_depth.value)});
    byId("doom-model-status").textContent = t("저장했습니다.");
  } catch (error) {
    byId("doom-model-status").textContent = error.message;
  } finally { button.disabled = false; }
};

function showModelSocket() {
  const enabled = byId("use-model-service").checked;
  byId("bot-model-field").hidden = byId("bot-model-status").hidden = enabled;
  byId("model-socket-field").hidden = !enabled;
  byId("service-model-field").hidden = !enabled;
  byId("bot-form").elements.model_socket.required = enabled;
}
byId("use-model-service").onchange = showModelSocket;
byId("close-created-key").onclick = () => byId("created-key-dialog").close();
byId("created-key-dialog").onclose = () => { byId("created-key").value = ""; };

function openEditor(bot) {
  const form = byId("bot-form");
  form.reset();
  form.dataset.id = bot?.id || "";
  const load = ++editorLoad;
  loadChoices(bot, load);
  const current = bot?.local_bot ? "" : bot?.model || "";
  form.elements.service_model.value = bot?.local_bot ? bot.model || "" : "";
  const select = form.elements.model;
  modelOptions(select, [], current, "자동 선택");
  byId("bot-model-status").textContent = "";
  api("/models").then(catalog => {
    if (load !== editorLoad) return;
    modelOptions(select, catalog.options, select.value, "자동 선택");
    if (!catalog.codex_available) byId("bot-model-status").textContent = t("Codex 모델 목록을 불러오지 못했습니다.");
  }).catch(error => { if (load === editorLoad) byId("bot-model-status").textContent = error.message; });
  byId("create-notification-access").hidden = Boolean(bot);
  byId("use-model-service").checked = Boolean(bot?.local_bot);
  form.elements.model_socket.value = bot?.model_socket || "";
  showModelSocket();
  byId("notification-key-settings").hidden = !bot;
  byId("notification-key").hidden = true;
  if (bot) {
    form.elements.namedItem("writable").checked=Boolean(bot.writable);
    for (const name of ["name", "role", "persona", "folder"]) form.elements.namedItem(name).value = bot[name];
  }
  byId("editor-title").textContent = t(bot ? "Bot 편집" : "새 Bot");
  byId("delete-bot").hidden = !bot;
  notice("", "editor-error");
  byId("editor").showModal();
}

byId("login-form").addEventListener("submit", (event) => {
  event.preventDefault();
  const remember = byId("remember").checked;
  const credentials = {username: byId("username").value.trim(), password: byId("password").value, remember};
  fetch("/api/login", {method:"POST", headers:{"Content-Type":"application/json"}, body:JSON.stringify(credentials)})
    .then(async response => { const data = await response.json(); if (!response.ok) throw new Error(data.error || t("요청 실패")); return login(data.token, remember); })
    .catch(error => notice(error.message));
});
byId("lock").addEventListener("click", async () => { try { await api("/logout", "POST"); lock(); notice(""); } catch (error) { notice(error.message); } });
byId("layout").addEventListener("change", updateLayout);
byId("new-bot").addEventListener("click", () => openEditor(null));
byId("edit-bot").addEventListener("click", () => openEditor(state.bot));
async function setNotificationAccess(method) {
  const form = byId("bot-form");
  const id = form.dataset.id;
  const key = byId("notification-key");
  try {
    const result = await api("/bots/" + id + "/notification-senders/1", method);
    if (form.dataset.id !== id || !byId("editor").open) return;
    key.value = result.token || "";
    key.hidden = !key.value;
    if (key.value) { key.focus(); key.select(); }
  } catch (error) { notice(error.message, "editor-error"); }
}
byId("issue-notification-key").onclick = () => setNotificationAccess("PUT");
byId("revoke-notification-key").onclick = () => setNotificationAccess("DELETE");
byId("editor").addEventListener("close", () => { byId("notification-key").value = ""; });
byId("cancel-bot").addEventListener("click", () => byId("editor").close());
byId("bot-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const form = event.currentTarget;
  const id = form.dataset.id;
  try {
    const bot = await api(id ? "/bots/" + id : "/bots", id ? "PUT" : "POST", {...Object.fromEntries(new FormData(form)),
      model:byId("use-model-service").checked ? form.elements.service_model.value : form.elements.model.value,
      ai_tools:toolChoices.dataset.ready ? Array.from(toolChoices.querySelectorAll("input:checked"), item => Number(item.value)) : undefined,
      writable:form.elements.writable.checked, allow_notifications:form.elements.allow_notifications.checked, model_socket:byId("use-model-service").checked ? form.elements.model_socket.value : ""});
    byId("editor").close();
    if (bot.token) {
      byId("created-key").value = bot.token;
      byId("created-key-dialog").showModal();
      byId("created-key").select();
    }
    await loadBots(bot.id);
    notice("");
  } catch (error) {
    notice(error.message, byId("editor").open ? "editor-error" : "notice");
  }
});
byId("delete-bot").addEventListener("click", async () => {
  if (!confirm(t("Bot과 작업 창을 삭제할까요? DB에 보존한 원문은 계속 조회할 수 있습니다."))) return;
  try {
    await api("/bots/" + byId("bot-form").dataset.id, "DELETE");
    byId("editor").close();
    await loadBots();
  } catch (error) {
    notice(error.message, byId("editor").open ? "editor-error" : "notice");
  }
});
byId("new-workspace").addEventListener("click", () => {
  byId("workspace-form").reset();
  notice("", "workspace-error");
  byId("workspace-dialog").showModal();
});
byId("cancel-workspace").addEventListener("click", () => byId("workspace-dialog").close());
byId("workspace-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const bot = state.bot;
  try {
    const item = await api("/bots/" + bot.id + "/workspaces", "POST",
      Object.fromEntries(new FormData(event.currentTarget)));
    byId("workspace-dialog").close();
    state.active = item.id;
    await selectBot(bot);
  } catch (error) {
    notice(error.message, byId("workspace-dialog").open ? "workspace-error" : "notice");
  }
});
byId("usage").addEventListener("click", async () => {
  try {
    const items = await api("/usage");
    const format = (value) => value == null ? "—" : value.toLocaleString(language);
    byId("usage-list").replaceChildren(...items.map((item) => {
      const row = element("div", "", "usage-entry");
      row.append(element("strong", item.date + " · " + t(item.model)),
        element("p", language === "en" ? `Requests ${item.requests} · Measured ${item.measured}` : "요청 " + item.requests + "회 · 토큰 집계 " + item.measured + "회"),
        element("p", language === "en" ? `Input ${format(item.input)} · Output ${format(item.output)} · Cached ${format(item.cached)}` : "입력 " + format(item.input) + " · 출력 " + format(item.output) + " · 캐시 " + format(item.cached)));
      return row;
    }));
    if (!items.length) byId("usage-list").append(element("p", t("기록된 모델 요청이 없습니다.")));
    byId("usage-dialog").showModal();
  } catch (error) {
    notice(error.message);
  }
});
byId("close-usage").addEventListener("click", () => byId("usage-dialog").close());
document.addEventListener("visibilitychange", refresh);
window.addEventListener("online", refresh);
setInterval(refresh, 1400);
let memberVersion=0;
async function refreshMember(){
  if(!state.member || document.hidden)return;
  const version=++memberVersion, select=byId("member-bot");
  try {
    const bots=await api("/member/bots");
    if(version!==memberVersion)return;
    const previous=select.value;
    select.replaceChildren(...bots.map(b=>new Option(b.name,String(b.id))));
    if(bots.some(b=>String(b.id)===previous))select.value=previous;
    byId("member-empty").hidden=bots.length>0;
    byId("member-room").hidden=!bots.length;
    window.renderNotificationDraft?.();
    if(!bots.length)return;
    const data=await api("/member/bots/"+select.value);
    if(version!==memberVersion)return;
    byId("member-history").replaceChildren(...data.turns.flatMap(row=>[
      addCopyButton(element("div", row.prompt, "message user"), row.prompt, "질문 복사"),
      row.output ? addCopyButton(renderMarkdown(row.output), row.output, "답변 복사") : element("div", row.status, "message")
    ]));
    byId("member-memory").textContent=data.memory || "";
    byId("member-schedules").replaceChildren(...data.schedules.map(row=>element("li",new Date(row.due*1000).toLocaleString()+" · "+row.prompt)));
    const bot=select.value;
    byId("member-files").replaceChildren(...data.files.map(file=>button(file.name,async()=>{
      try {const data=await api("/member/bots/"+bot,"POST",{action:"read_file",id:file.id}); if(state.member && select.value===bot)window.alert(data.text);}catch(e){notice(e.message);}
    })));
  } catch(e){if(version===memberVersion){byId("member-room").hidden=true;notice(e.message);}}
}
byId("member-bot").onchange=()=>{byId("member-room").hidden=true;refreshMember();};
const memberForm=byId("member-action");
memberForm.elements.action.onchange=()=>{
  for(const [name,action] of [["name","file"],["due","schedule"]]){
    const field=memberForm.elements[name]; field.hidden=memberForm.elements.action.value!==action; field.required=!field.hidden;
  }
};
memberForm.onsubmit=async event=>{
  event.preventDefault();
  const v=Object.fromEntries(new FormData(memberForm));v.language=language;
  if(v.action==="schedule")v.due=Math.floor(new Date(v.due).getTime()/1000);
  const session = state.token;
  const notificationId = v.action === "chat" ? window.notificationAttachment?.() : null;
  if (notificationId) v.notification_id = notificationId;
  try {
    await api("/member/bots/"+byId("member-bot").value,"POST",v);
    if (session !== state.token) return;
    window.clearNotificationAttachment?.(notificationId);
    memberForm.elements.text.value="";
    await refreshMember();
  }
  catch(e){notice(e.message);}
};
async function showAccounts(){
  const users=await api("/accounts"), bots=await api("/bots");
  byId("account-grants").replaceChildren(...users.map(user=>{
    const group=element("fieldset");group.append(element("legend",user.username));
    for(const bot of bots){
      const label=element("label"),box=element("input");box.type="checkbox";box.checked=user.bots.includes(bot.id);
      box.onchange=async()=>{box.disabled=true;try{await api("/accounts/"+user.id+"/bots/"+bot.id,box.checked?"PUT":"DELETE");}
        catch(e){box.checked=!box.checked;byId("account-error").textContent=e.message;}finally{box.disabled=false;}};
      label.append(box,document.createTextNode(bot.name));group.append(label);
    }
    group.append(button(language === "en" ? "Delete account" : "계정 삭제", async () => {
      const message = language === "en"
        ? `Permanently delete account “${user.username}” and all its conversations, usage, memories, schedules, files and bot access? This cannot be undone.`
        : `“${user.username}” 계정과 해당 계정의 대화, 사용량, 기억, 예약, 파일 및 봇 접근 권한을 영구 삭제할까요? 복구할 수 없습니다.`;
      if (!window.confirm(message)) return;
      try {
        await api("/accounts/" + user.id, "DELETE");
        byId("account-error").textContent = "";
        await showAccounts();
      } catch (error) { byId("account-error").textContent = error.message; }
    }));
    return group;
  }));
}
byId("accounts-button").onclick=async()=>{byId("accounts-dialog").showModal();try{await showAccounts();}catch(e){byId("account-error").textContent=e.message;}};
byId("accounts-close").onclick=()=>byId("accounts-dialog").close();
byId("member-create").onsubmit=async event=>{
  event.preventDefault();const form=event.currentTarget;
  try{await api("/accounts","POST",Object.fromEntries(new FormData(form)));form.reset();byId("account-error").textContent="";await showAccounts();}
  catch(e){byId("account-error").textContent=e.message;}
};
if (state.token) login(state.token).catch((error) => notice(error.message));

byId("language").addEventListener("change", (event) => {
  language = event.target.value;
  localStorage.setItem("doom-language", language);
  applyLanguage();
  if (state.view === "vault") loadVault();
  if (state.view === "settings") showTools(library);
  if (headerMenuToggle.getAttribute("aria-expanded") === "true") headerMenu.setAttribute("aria-label", t("메뉴"));
  for (const copy of document.querySelectorAll(".copy-message")) {
    copy.textContent = t("복사");
    copy.setAttribute("aria-label", t(copy.dataset.copyLabel));
  }
  if (byId("accounts-dialog").open) showAccounts().catch(error => { byId("account-error").textContent = error.message; });
  if(state.doom){
    state.doom.send.textContent=t("보내기");state.doom.attach.textContent=t("첨부");
    state.doom.root.querySelector("textarea").placeholder=t("Doom에게 메시지 보내기");
    updatePaneStatus(state.doom);state.doom.signature=null;
  }
  if(state.view==="tower")paintTower(state.towerData);
  notice("");
  for (const item of state.workspaces.filter(item => item.open)) {
    const pane = state.panes.get(item.id);
    pane.root.querySelector(".pane-header button").textContent = t("닫기");
    const input = pane.root.querySelector("textarea");
    input.placeholder = t(item.id===-1 ? "Doom에게 메시지 보내기" : "GPT에 메시지 보내기");
    input.setAttribute("aria-label", item.title + " " + t("메시지"));
    pane.send.textContent = t("보내기");
    pane.root.querySelector(".separator").setAttribute("aria-label", t("격자 가로 경계 조절"));
    if (pane.signature !== null) {
      const turns = JSON.parse(pane.signature);
      pane.signature = null;
      paintTurns(pane, turns);
    }
  }
  renderWorkspaces(state.workspaces.map(item => ({ ...item, running: state.panes.get(item.id)?.running ?? item.running })));
});

const vaultDetail = byId("vault-detail");
vaultDetail.onclose = () => { if (!vaultDetail.open) vaultDetail.replaceChildren(); };
const vaultGrid = byId("vault-grid");
const vaultStatus = byId("vault-status");
const vaultSearch = byId("vault-search");
const vaultKind = byId("vault-kind");
const vaultMore = byId("vault-more");
let vaultFiles = null;
let vaultVersion = 0;
let vaultLimit = 24;

const vaultSelect = byId("vault-select");
const vaultAll = byId("vault-all");
const vaultDelete = byId("vault-delete");
const vaultError = byId("vault-error");
const vaultSelected = new Set();
let vaultSelecting = false;
let vaultDeleting = false;

function syncVaultSelection() {
  const tiles = [...vaultGrid.children];
  const available = tiles.filter(tile => !tile.file.busy);
  vaultSelect.disabled = vaultDeleting || (!vaultSelecting && !available.length);
  vaultSelect.textContent = t(vaultSelecting ? "취소" : "선택");
  vaultAll.hidden = vaultDelete.hidden = !vaultSelecting;
  vaultAll.disabled = vaultDeleting || !available.length;
  vaultAll.textContent = t(available.length && available.length === vaultSelected.size ? "선택 해제" : "표시된 항목 선택");
  vaultDelete.disabled = vaultDeleting || !vaultSelected.size;
  vaultDelete.textContent = t(vaultDeleting ? "삭제 중…" : "선택 삭제");
  for (const input of [vaultKind, vaultSearch, vaultMore, byId("vault-refresh")]) input.disabled = vaultDeleting;
  for (const tile of tiles) {
    tile.disabled = vaultSelecting && (vaultDeleting || tile.file.busy);
    if (vaultSelecting) tile.setAttribute("aria-pressed", String(vaultSelected.has(tile.file)));
    else tile.removeAttribute("aria-pressed");
    tile.title = vaultSelecting && tile.file.busy ? t("작업 중") : tile.file.name;
  }
  if (vaultSelecting) {
    const count = vaultSelected.size;
    vaultStatus.textContent = language === "en" ? count + " selected" : count + "개 선택";
  }
}

function resetVaultSelection() {
  vaultSelecting = vaultDeleting = false;
  vaultSelected.clear();
  vaultError.textContent = "";
  syncVaultSelection();
}

vaultSelect.onclick = () => {
  if (vaultSelecting) {
    resetVaultSelection();
    renderVault(false);
  } else {
    vaultSelecting = true;
    syncVaultSelection();
  }
};
vaultAll.onclick = () => {
  const available = [...vaultGrid.children].filter(tile => !tile.file.busy);
  if (vaultSelected.size === available.length) vaultSelected.clear();
  else for (const tile of available) vaultSelected.add(tile.file);
  syncVaultSelection();
};
vaultDelete.onclick = async () => {
  if (vaultDeleting || !vaultSelected.size) return;
  const files = [...vaultSelected];
  const size = vaultSize(files.reduce((sum,file) => sum + file.size, 0));
  const warning = language === "en"
    ? `Permanently delete ${files.length} selected file(s) (${size}) from the library and linked chats? Chat text and external originals will remain.`
    : `선택한 파일 ${files.length}개(${size})를 보관함과 연결된 대화에서 영구 삭제할까요? 대화 내용과 별도로 저장한 원본은 유지됩니다.`;
  if (!confirm(warning)) return;
  const version = vaultVersion;
  vaultDeleting = true;
  vaultError.textContent = "";
  syncVaultSelection();
  try {
    await api("/vault/delete", "POST", files.map(({source, turn, id}) => ({source, turn, id})));
    if (version !== vaultVersion) {
      if (state.token && state.view === "vault") loadVault();
      return;
    }
    vaultFiles = vaultFiles.filter(file => !vaultSelected.has(file));
    resetVaultSelection();
    renderVault(false);
  } catch (error) {
    if (version !== vaultVersion) return;
    vaultDeleting = false;
    vaultError.textContent = error.message;
    syncVaultSelection();
  }
};

function clearVault() {
  vaultDetail.close();
  ++vaultVersion;
  vaultFiles = null;
  vaultSearch.value = vaultKind.value = "";
  vaultGrid.replaceChildren();
  resetVaultSelection();
  vaultStatus.textContent = "";
  vaultMore.hidden = true;
}

async function loadVault() {
  vaultDetail.close();
  vaultSearch.placeholder = language === "en" ? "Search" : "검색";
  const version = ++vaultVersion;
  vaultFiles = null;
  vaultGrid.replaceChildren();
  resetVaultSelection();
  vaultMore.hidden = true;
  vaultStatus.textContent = t("불러오는 중…");
  try {
    const files = await api("/vault");
    if (version !== vaultVersion) return;
    for (const file of files) {
      if (file.source === "generated") {
        file.name = "Doom-" + file.turn + "-" + file.id + "." + file.mime.split("/")[1];
        file.original = "/api/generated-images/" + file.id;
        file.preview = file.original + "/preview";
      } else {
        file.original = "/api/attachments/" + file.id;
        file.preview = attachmentImagePath(file);
      }
      file.kind = file.preview ? "image" : attachmentVideoType(file) || file.mime.startsWith("video/") ? "video" : "other";
      file.context = [file.bot, file.workspace, "#" + file.turn, file.parent && "Doom #" + file.parent]
        .filter(Boolean).filter((v,i,a) => a.indexOf(v) === i).join(" / ");
    }
    vaultFiles = files;
    renderVault();
  } catch (e) {
    if (version === vaultVersion) vaultStatus.textContent = e.message;
  }
}

function vaultSize(bytes) {
  return bytes < 1024 ? bytes + " B" : bytes < 1048576 ?
    Math.ceil(bytes / 1024) + " KiB" : (bytes / 1048576).toFixed(1) + " MiB";
}

function vaultCard(file) {
  const tile = button("", () => {
    if (!vaultSelecting) return openVaultDetail(file);
    if (vaultSelected.has(file)) vaultSelected.delete(file);
    else vaultSelected.add(file);
    syncVaultSelection();
  });
  tile.title = file.name;
  const frame = element(file.kind === "video" ? "doom-poster" : "doom-image", "", "vault-tile");
  const caption = element("span", file.name, "vault-caption");
  tile.setAttribute("aria-label", file.name);
  tile.append(frame, caption);
  if (file.preview) {
    const image = element("img");
    image.alt = "";
    const failed = () => { frame.textContent = t("파일을 읽지 못했습니다."); };
    image.onerror = failed;
    frame.append(image);
    fetchChatMedia(file.preview).then(blob => {
      if (!frame.isConnected) return;
      frame.imageUrl = URL.createObjectURL(blob);
      image.src = frame.imageUrl;
    }).catch(failed);
  } else {
    const video = file.kind === "video";
    frame.classList.add(video ? "vault-film" : "vault-doc");
    frame.innerHTML = video
      ? '<svg viewBox="0 0 32 32" aria-hidden="true"><circle cx="16" cy="16" r="14"/><path fill="currentColor" d="M13 10l9 6-9 6z"/></svg>'
      : '<svg viewBox="0 0 32 32" aria-hidden="true"><path d="M6 2h13l7 7v21H6zM19 2v8h7M11 16h10m-10 5h7"/></svg>';
    const ext = file.name.match(/\.([a-z0-9]{1,10})$/i)?.[1];
    frame.append(element("span", ext || t(video ? "영상" : "기타 파일")));
    const type = attachmentVideoType(file);
    if (type && file.size <= 24 * 1024 * 1024) frame.posterSource = {path:file.original, type};
  }
  return tile;
}

function openVaultDetail(file) {
  const title = element("strong", file.name);
  title.id = "vault-name";
  const close = button(t("닫기"), () => vaultDetail.close());
  const header = element("div", "", "vault-actions");
  header.append(title, close);
  const preview = element("div", "", "vault-preview");
  const type = attachmentVideoType(file);
  if (file.preview) {
    preview.append(chatImage(file.source + file.id, file.name, file.original, file.preview, document.createDocumentFragment()));
  } else if (type) {
    preview.append(chatVideo(file, type));
  } else {
    preview.textContent = file.name.match(/\.([a-z0-9]{1,10})$/i)?.[1].toUpperCase() || file.mime;
  }
  const actions = element("div", "", "vault-actions");
  const remove = button(t(file.busy ? "작업 중" : "삭제"), async () => {
    const warning = language === "en" ?
      "Permanently delete this file from the library and linked chats? Chat text and external originals will remain." :
      "보관함과 연결된 대화에서 이 파일을 영구 삭제할까요? 대화 내용과 별도로 저장한 원본은 유지됩니다.";
    if (!confirm([file.name, file.context, warning].join("\n"))) return;
    remove.disabled = true;
    const version = vaultVersion;
    try {
      await api("/vault/" + file.source + "/" + file.turn + "/" + file.id, "DELETE");
      if (version !== vaultVersion) {
        if (state.token && state.view === "vault") loadVault();
        return;
      }
      vaultDetail.close();
      vaultFiles = vaultFiles.filter(item => item !== file);
      renderVault(false);
    } catch (error) {
      if (version === vaultVersion) {
        remove.disabled = false;
        vaultDetail.append(element("p", error.message, "danger"));
      }
    }
  });
  remove.disabled = file.busy;
  actions.append(button(t("다운로드"), () => downloadFile(file, file.original)), remove);
  const date = new Date(file.date.replace(" ", "T") + "Z").toLocaleDateString(language);
  vaultDetail.replaceChildren(header, preview, element("p", file.context),
    element("small", date + " / " + vaultSize(file.size)), actions);
  vaultDetail.showModal();
}

function renderVault(reset = true) {
  if (!vaultFiles) return;
  if (reset) vaultLimit = 24;
  const query = vaultSearch.value.trim().toLowerCase();
  const matches = vaultFiles.filter(file => (!vaultKind.value || vaultKind.value === file.kind)
    && (file.name + " " + file.context).toLowerCase().includes(query));
  vaultStatus.textContent = matches.length ?
    matches.length + (language === "en" ? (matches.length === 1 ? " file, " : " files, ") : "개, ") + vaultSize(matches.reduce((n,f) => n + f.size, 0))
    : t("파일이 없습니다.");
  const visible = matches.slice(0, vaultLimit);
  for (const card of [...vaultGrid.children]) if (!visible.includes(card.file)) card.remove();
  for (const file of visible.slice(vaultGrid.childElementCount)) {
    const card = vaultCard(file);
    card.file = file;
    vaultGrid.append(card);
  }
  vaultMore.hidden = matches.length <= vaultLimit;
  syncVaultSelection();
}
vaultKind.onchange = vaultSearch.oninput = () => {
  vaultGrid.replaceChildren();
  resetVaultSelection();
  renderVault();
};
byId("vault-refresh").onclick = loadVault;
vaultMore.onclick = () => { vaultLimit += 24; renderVault(false); };
