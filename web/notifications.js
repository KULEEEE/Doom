(() => {
  const toggle = byId("notification-toggle");
  const panel = byId("notification-panel");
  const list = byId("notification-list");
  const badge = byId("notification-count");
  const status = byId("notification-status");
  const clearButton = byId("notification-clear-read");
  const strings = {
    heading: ["알림", "Notifications"],
    close: ["닫기", "Close"],
    empty: ["받은 알림이 없습니다.", "No notifications."],
    ask: ["둠에 물어보기", "Ask Doom"],
    remove: ["첨부 제거", "Remove attachment"],
    link: ["원문 보기", "Open original"],
    read: ["읽음 처리", "Mark as read"],
    unread: ["미확인", "Unread"],
    clear: ["읽은 알림 지우기", "Clear read"],
    clearFailed: ["읽은 알림을 지우지 못했습니다.", "Could not clear read notifications."],
    cleared: ["읽은 알림을 지웠습니다.", "Read notifications cleared."],
    nothingToClear: ["지울 읽은 알림이 없습니다.", "No read notifications to clear."],
    failed: ["알림을 불러오지 못했습니다.", "Could not load notifications."],
    question: ["알림과 함께 보낼 질문을 입력하세요.", "Enter a question to send with the notification."],
  };
  const label = key => strings[key][language === "en" ? 1 : 0];
  let inbox = { items: [], unread: 0 };
  let attachment = null;
  let activeRequest = null;
  let signature = "";
  let failed = false;
  let clearing = false;
  let clearStatus = "";

  function title(item) {
    return item.title || item.identity || label("heading");
  }

  function displayPanel(open, restoreFocus = false) {
    panel.hidden = !open;
    toggle.setAttribute("aria-expanded", String(open));
    if (open) {
      closeHeaderMenu();
      clearStatus = "";
      paint();
      byId("notification-close").focus();
      refreshNotifications();
    } else if (restoreFocus) {
      toggle.focus();
    }
  }

  function canAsk() {
    return state.member ? Boolean(byId("member-bot").value) : Boolean(state.doom);
  }

  function attach(item) {
    if (!canAsk()) return;
    attachment = item;
    displayPanel(false);
    if (state.member) {
      memberForm.elements.action.value = "chat";
      memberForm.elements.action.onchange();
    } else {
      switchView("doom");
    }
    renderNotificationDraft();
    (state.member ? memberForm.elements.text : state.doom.root.querySelector("textarea")).focus();
  }

  async function markRead(item) {
    const token = state.token;
    try {
      await api("/notifications/" + item.id + "/read", "POST");
      if (token === state.token) {
        if (activeRequest) await activeRequest;
        refreshNotifications();
      }
    } catch {
      if (token === state.token && !panel.hidden) {
        status.textContent = label("failed");
        status.hidden = false;
      }
    }
  }

  async function clearRead() {
    const token = state.token;
    clearing = true;
    clearStatus = "";
    paint();
    try {
      const { cleared } = await api("/notifications/clear-read", "POST");
      await activeRequest;
      if (token !== state.token) return;
      clearStatus = cleared ? "cleared" : "nothingToClear";
      refreshNotifications();
    } catch {
      if (token === state.token) clearStatus = "clearFailed";
    } finally {
      if (token === state.token) {
        clearing = false;
        paint();
      }
    }
  }

  function card(item, expanded) {
    const details = element("details", "", "notification-item");
    details.dataset.id = item.id;
    details.classList.toggle("unread", !item.read_at);
    details.open = expanded;
    const summary = element("summary");
    const heading = element("span", "", "notification-card-heading");
    heading.append(element("span", title(item), "notification-title"));
    const observed = new Date(item.observed_at);
    if (!Number.isNaN(observed.getTime())) {
      const time = element("time", observed.toLocaleString(language === "en" ? "en" : "ko", {
        month: "short", day: "numeric", hour: "numeric", minute: "2-digit"
      }));
      time.dateTime = observed.toISOString();
      time.title = observed.toLocaleString(language === "en" ? "en" : "ko");
      heading.append(time);
    }
    summary.append(heading);
    const meta = [item.sender || label("heading")];
    if (!item.read_at) meta.push(label("unread"));
    summary.append(element("small", meta.join(" · ")));
    summary.addEventListener("click", () => {
      if (!details.open && !item.read_at) markRead(item);
    });
    details.append(summary);
    const body = element("div", "", "notification-detail");
    const content = item.body ?? JSON.stringify(item.after ?? {}, null, 2);
    body.append(element("p", content, "notification-body"));
    if (item.url && /^https?:\/\//i.test(item.url)) {
      const link = element("a", label("link"));
      link.href = item.url;
      link.target = "_blank";
      link.rel = "noopener noreferrer";
      body.append(link);
    }
    const actions = element("div", "", "actions");
    const ask = button(label("ask"), () => attach(item));
    ask.disabled = !canAsk();
    actions.append(ask);
    if (!item.read_at) actions.append(button(label("read"), () => markRead(item)));
    body.append(actions);
    details.append(body);
    return details;
  }

  function paint() {
    toggle.hidden = !state.token;
    byId("notification-label").textContent = label("heading");
    toggle.setAttribute("aria-label", label("heading") + " · " + label("unread") + " " + inbox.unread);
    badge.hidden = !inbox.unread;
    badge.textContent = inbox.unread > 99 ? "99+" : String(inbox.unread);
    if (panel.hidden) return;
    byId("notification-heading").textContent = label("heading");
    byId("notification-close").textContent = label("close");
    clearButton.textContent = label("clear");
    clearButton.disabled = clearing;
    const message = failed ? "failed" : clearStatus;
    status.hidden = !message;
    status.textContent = message ? label(message) : "";
    const next = JSON.stringify([language, canAsk(), inbox.items]);
    if (next === signature) return;
    signature = next;
    const opened = new Set([...list.querySelectorAll("details[open]")].map(node => node.dataset.id));
    const focused = document.activeElement.closest(".notification-item")?.dataset.id;
    list.replaceChildren(...(inbox.items.length ?
      inbox.items.map(item => card(item, opened.has(String(item.id)))) : [element("p", label("empty"))]));
    if (focused) {
      const summary = [...list.children].find(node => node.dataset.id === focused)?.querySelector("summary");
      (summary || byId("notification-close")).focus();
    }
  }

  function refreshNotifications() {
    const token = state.token;
    if (!token || document.hidden || activeRequest) return;
    activeRequest = api("/notifications").then(data => {
      if (token !== state.token) return;
      inbox = data; failed = false; paint();
    }).catch(() => {
      if (token !== state.token) return;
      failed = true; paint();
    }).finally(() => {
      if (token === state.token) activeRequest = null;
    });
  }

  function renderNotificationDraft() {
    const draft = byId(state.member ? "member-notification" : "doom-notification");
    if (!draft) return;
    const visible = attachment && (!state.member || memberForm.elements.action.value === "chat");
    draft.hidden = !visible;
    draft.replaceChildren();
    if (visible) {
      draft.append(element("span", label("heading") + " · " + title(attachment)),
        button(label("remove"), () => window.clearNotificationAttachment(attachment.id)));
    }
    if (!panel.hidden) paint();
  }

  window.resetNotifications = () => {
    inbox = { items: [], unread: 0 };
    attachment = null; activeRequest = null; signature = ""; failed = false;
    clearing = false; clearStatus = "";
    list.replaceChildren();
    displayPanel(false);
    paint();
    renderNotificationDraft();
  };
  window.notificationAttachment = () => attachment?.id ?? null;
  window.clearNotificationAttachment = id => {
    if (attachment && attachment.id === id) {
      attachment = null;
      renderNotificationDraft();
    }
  };
  window.notificationQuestionRequired = () => notice(label("question"));
  window.refreshNotifications = refreshNotifications;
  window.renderNotificationDraft = renderNotificationDraft;
  toggle.addEventListener("click", () => displayPanel(panel.hidden, true));
  byId("header-menu-toggle").addEventListener("click", () => displayPanel(false));
  clearButton.addEventListener("click", clearRead);
  byId("notification-close").addEventListener("click", () => displayPanel(false, true));
  document.addEventListener("keydown", event => {
    if (event.key === "Escape" && !panel.hidden && panel.contains(document.activeElement)) {
      displayPanel(false, true);
    }
  });
  byId("language").addEventListener("change", () => { paint(); renderNotificationDraft(); });
  memberForm.elements.action.addEventListener("change", renderNotificationDraft);
  document.addEventListener("visibilitychange", refreshNotifications);
  window.addEventListener("online", refreshNotifications);
  setInterval(refreshNotifications, 5000);
  refreshNotifications();
})();
