(() => {
  const toggle = byId("screen-toggle"), panel = byId("screen-panel");
  const stage = byId("screen-stage"), video = stage.querySelector("video"), image = stage.querySelector("img");
  const control = byId("screen-control"), expand = byId("screen-expand"), keys = byId("screen-keys");
  let active, peer, url, ready = false, message;
  const status = (ko, en) => {
    message = [ko, en];
    byId("screen-status").textContent = language === "en" ? en : ko;
  };
  byId("language").addEventListener("change", () => { if (message) status(...message); });
  function setControl(on) {
    control.setAttribute("aria-pressed", String(on));
    keys.hidden = !on;
    keys.reset();
    if (viewer && ready) {
      viewer.viewOnly = !on;
      if (on) {
        viewer.focus();
        status("화면 공유 · 제어 중", "Screen Sharing · Control on");
      } else {
        viewer.blur();
        status("화면 공유 · 보기 전용", "Screen Sharing · View only");
      }
    }
  }
  const share = byId("screen-share"), loginForm = byId("screen-auth");
  const lockView = byId("screen-lock-view");
  const retry = byId("screen-retry");
  let socket, viewer;
  function close() {
    active?.abort();
    active = null;
    const oldViewer = viewer;
    viewer = null;
    keys.querySelector("input").type = "text";
    oldViewer?.disconnect();
    socket?.close();
    socket = null;
    share.replaceChildren();
    share.hidden = loginForm.hidden = retry.hidden = true;
    loginForm.reset();
    stage.hidden = control.hidden = lockView.hidden = false;
    peer?.close();
    peer = null;
    video.srcObject = null;
    video.hidden = image.hidden = panel.hidden = true;
    image.removeAttribute("src");
    if (url) URL.revokeObjectURL(url);
    url = null;
    ready = false;
    setControl(false);
    panel.classList.remove("expanded");
    expand.setAttribute("aria-pressed", "false");
    toggle.setAttribute("aria-expanded", "false");
    points.clear();
    scale = 1;
    x = y = 0;
    transform();
  }
  window.closeMacScreen = close;
  window.addEventListener("pagehide", close);
  document.addEventListener("visibilitychange", () => { if (document.hidden) close(); });
  document.addEventListener("keydown", e => { if (e.key === "Escape" && active) close(); });
  byId("screen-close").onclick = close;
  expand.onclick = () => expand.setAttribute("aria-pressed", String(panel.classList.toggle("expanded")));
  control.onclick = () => { if (ready) setControl(keys.hidden); };
  function live() {
    ready = true;
    status("실시간", "Live");
  }
  async function fallback(signal) {
    const response = await fetch("/api/display", {
      method: "POST", signal, cache: "no-store",
      headers: {Authorization: "Bearer " + state.token, "Content-Type": "application/json"},
      body: JSON.stringify({type: "jpeg"})
    });
    if (response.status === 401) return lock();
    if (!response.ok) throw new Error((await response.json()).error);
    const reader = response.body.getReader();
    let chunk = new Uint8Array();
    async function take(count) {
      const bytes = new Uint8Array(count);
      let pos = 0;
      while (pos < count) {
        if (!chunk.length) {
          const {done, value} = await reader.read();
          if (done) throw new Error("Stream ended");
          chunk = value;
        }
        const n = Math.min(chunk.length, count - pos);
        bytes.set(chunk.subarray(0,n),pos);
        chunk = chunk.subarray(n);
        pos += n;
      }
      return bytes;
    }
    while (!signal.aborted) {
      const size = new DataView((await take(4)).buffer).getUint32(0);
      if (!size || size > 8388608) throw new Error("Invalid frame");
      const frame = await take(size);
      if (signal.aborted) return;
      const previous = url;
      url = URL.createObjectURL(new Blob([frame], {type:"image/jpeg"}));
      image.src = url;
      image.hidden = false;
      if (previous) URL.revokeObjectURL(previous);
      if (!ready) live();
    }
  }
  async function connect(signal) {
    const pc = peer = new RTCPeerConnection({iceServers: []});
    pc.addTransceiver("video", {direction:"recvonly"});
    const ended = new Promise(resolve => {
      pc.onconnectionstatechange = () => {
        if (["failed","disconnected","closed"].includes(pc.connectionState)) resolve();
      };
      signal.addEventListener("abort", resolve, {once:true});
      const timer = setTimeout(() => { if (!ready) resolve(); }, 12000);
      pc.ontrack = e => {
        if (signal.aborted || pc !== peer) return;
        video.srcObject = new MediaStream([e.track]);
        video.hidden = false;
        video.onplaying = () => {
          if (!signal.aborted && pc === peer) { clearTimeout(timer); live(); }
        };
        e.track.onended = resolve;
        video.play().catch(resolve);
      };
    });
    await pc.setLocalDescription(await pc.createOffer());
    if (signal.aborted) return;
    const answer = await api("/display", "POST", pc.localDescription.toJSON());
    if (signal.aborted) return;
    await pc.setRemoteDescription(answer);
    await ended;
  }
  loginForm.onsubmit = event => {
    event.preventDefault();
    const fields = loginForm.elements;
    viewer?.sendCredentials({username: fields.username.value, password: fields.password.value});
    loginForm.reset();
    loginForm.hidden = true;
    status("인증 중…", "Signing in…");
  };
  retry.onclick = lockView.onclick = async () => {
    const expanded = panel.classList.contains("expanded");
    close();
    const {signal} = active = new AbortController();
    panel.hidden = false;
    toggle.setAttribute("aria-expanded", "true");
    if (expanded) expand.click();
    stage.hidden = control.hidden = lockView.hidden = true;
    status("화면 공유 연결 중…", "Connecting to Screen Sharing…");
    function failed(ko, en) {
      if (signal.aborted) return;
      close();
      active = new AbortController();
      panel.hidden = retry.hidden = false;
      stage.hidden = control.hidden = lockView.hidden = true;
      toggle.setAttribute("aria-expanded", "true");
      if (expanded) expand.click();
      status(ko, en);
    }
    const disconnected = () => failed("Mac 화면 공유 연결이 종료됐습니다. 계정과 접근 권한을 확인하세요.",
      "Mac Screen Sharing disconnected. Check the account and access permissions.");
    try {
      const {default: RFB} = await import("/rfb.js");
      if (signal.aborted) return;
      const endpoint = new URL("/screen-share", location.href);
      endpoint.protocol = location.protocol === "https:" ? "wss:" : "ws:";
      const ws = socket = new WebSocket(endpoint);
      ws.onopen = () => { if (!signal.aborted) ws.send(state.token); };
      ws.onclose = disconnected;
      ws.onmessage = event => {
        if (signal.aborted) return;
        if (event.data !== "ready") {
          failed("Mac 시스템 설정 → 일반 → 공유에서 화면 공유를 켜고 사용할 계정의 접근을 허용하세요.",
            "On the Mac, turn on Screen Sharing in System Settings → General → Sharing and allow your account.");
          return;
        }
        try {
          ws.onclose = ws.onmessage = null;
          share.hidden = false;
          const rfb = viewer = new RFB(share, ws, {shared: true});
          rfb.viewOnly = true;
          rfb.scaleViewport = true;
          rfb.addEventListener("credentialsrequired", e => {
            if (signal.aborted) return;
            const account = e.detail.types.includes("username");
            loginForm.elements.username.parentElement.hidden = !account;
            loginForm.elements.username.required = account;
            loginForm.hidden = false;
            status(account ? "Mac 계정으로 인증" : "VNC 암호 입력", account ? "Sign in to Mac" : "Enter VNC password");
          });
          rfb.addEventListener("connect", () => {
            if (signal.aborted || viewer !== rfb) return;
            ready = true;
            control.hidden = false;
            keys.querySelector("input").type = "password";
            setControl(false);
          });
          rfb.addEventListener("disconnect", disconnected);
          rfb.addEventListener("securityfailure", () => failed(
            "Mac 화면 공유 인증 실패 · Mac 계정 이름과 암호, 공유 접근 권한을 확인하세요.",
            "Mac authentication failed. Check your Mac username, password and Screen Sharing access."
          ));
        } catch { disconnected(); }
      };
    } catch { disconnected(); }
  };
  toggle.onclick = async () => {
    if (active) return close();
    const {signal} = active = new AbortController();
    panel.hidden = false;
    toggle.setAttribute("aria-expanded", "true");
    status("연결 중…", "Connecting…");
    while (!signal.aborted) {
      try {
        const locked = await api("/display/locked").catch(() => false);
        if (signal.aborted) return;
        if (locked) return lockView.onclick();
        try { await connect(signal); } catch (error) {
          if (error.message.includes("Screen Recording")) throw error;
        }
        if (signal.aborted) return;
        peer?.close();
        peer = null;
        video.srcObject = null;
        video.hidden = true;
        ready = false;
        setControl(false);
        status("다시 연결 중…", "Reconnecting…");
        await fallback(signal);
      } catch (error) {
        if (signal.aborted) return;
        // Screen Sharing authenticates separately using the Mac account.
        if (error.message.includes("Screen Recording")) return lockView.onclick();
      }
      if (signal.aborted) return;
      image.hidden = true;
      image.removeAttribute("src");
      if (url) URL.revokeObjectURL(url);
      url = null;
      ready = false;
      setControl(false);
      status("Mac 화면 대기 중 · 잠겨 있다면 잠금을 해제하세요", "Waiting for Mac screen · Unlock the Mac if locked");
      await new Promise(resolve => setTimeout(resolve, 3000));
    }
  };
  // Send input to the authenticated Screen Sharing session, which may
  // have a different desktop and focus from the local console.
  const shortcuts = {
    "app-switch": [0xffeb, "MetaLeft", 0xff09, "Tab"],
    "window-switch": [0xffeb, "MetaLeft", 0x60, "Backquote"],
    "select-all": [0xffeb, "MetaLeft", 0x61, "KeyA"],
    "mission-control": [0xffe3, "ControlLeft", 0xff52, "ArrowUp"],
    "previous-space": [0xffe3, "ControlLeft", 0xff51, "ArrowLeft"],
    "next-space": [0xffe3, "ControlLeft", 0xff53, "ArrowRight"]
  };
  function shareInput(action, args) {
    if (action === "text") {
      for (const character of args.text) {
        const code = character.codePointAt(0);
        viewer.sendKey(code <= 255 ? code : 0x01000000 + code);
      }
    } else if (action === "enter") {
      viewer.sendKey(0xff0d, "Enter");
    } else if (action === "backspace") {
      viewer.sendKey(0xff08, "Backspace");
    } else if (action === "shortcut") {
      const [modifier, modifierCode, key, code] = shortcuts[args.shortcut];
      viewer.sendKey(modifier, modifierCode, true);
      try {
        viewer.sendKey(key, code);
      } finally {
        viewer.sendKey(modifier, modifierCode, false);
      }
    } else if (action === "scroll") {
      const canvas = share.querySelector("canvas");
      const rect = canvas.getBoundingClientRect();
      canvas.dispatchEvent(new WheelEvent("wheel", {
        clientX: rect.left + rect.width / 2, clientY: rect.top + rect.height / 2,
        deltaY: -args.lines * 20, cancelable: true
      }));
    }
  }
  async function post(action, args = {}) {
    if (!ready || keys.hidden) return;
    const session = active;
    try {
      if (viewer) return shareInput(action, args);
      await api("/display/input", "POST", {action, ...args});
    } catch {
      if (session !== active) return;
      setControl(false);
      if (viewer) status("화면 공유 입력 실패", "Screen Sharing input failed");
      else status("손쉬운 사용 권한 확인", "Check Accessibility access");
    }
  }
  keys.onsubmit = e => {
    e.preventDefault();
    const input = keys.querySelector("input");
    if (input.value) post("text", {text:input.value});
    input.value = "";
  };
  byId("screen-backspace").onclick = () => post("backspace");
  keys.querySelector("input").addEventListener("keydown", e => {
    if (e.key !== "Backspace" || e.isComposing || e.target.value) return;
    e.preventDefault();
    post("backspace");
  });
  for (const shortcut of keys.querySelectorAll("[data-shortcut]")) {
    shortcut.onclick = () => post("shortcut", {shortcut: shortcut.dataset.shortcut});
  }
  byId("screen-enter").onclick = () => post("enter");
  byId("screen-up").onclick = () => post("scroll", {lines:4});
  byId("screen-down").onclick = () => post("scroll", {lines:-4});
  stage.onwheel = e => {
    if (keys.hidden) return;
    e.preventDefault();
    post("scroll", {lines:-Math.sign(e.deltaY)*3});
  };
  const points = new Map();
  let scale = 1, x = 0, y = 0, tap, distance;
  function transform() {
    const limit = (v, size) => Math.max(-size*(scale-1)/2, Math.min(size*(scale-1)/2, v));
    x = limit(x,stage.clientWidth);
    y = limit(y,stage.clientHeight);
    video.style.transform = image.style.transform = `translate(${x}px,${y}px) scale(${scale})`;
  }
  function gap() {
    const [a,b] = points.values();
    return Math.max(1,Math.hypot(a.clientX-b.clientX,a.clientY-b.clientY));
  }
  stage.onpointerdown = e => {
    stage.setPointerCapture(e.pointerId);
    points.set(e.pointerId,e);
    tap = points.size === 1 ? e : null;
    if (points.size === 2) distance = gap();
  };
  stage.onpointermove = e => {
    const prev = points.get(e.pointerId);
    if (!prev) return;
    points.set(e.pointerId,e);
    if (tap && Math.hypot(e.clientX-tap.clientX,e.clientY-tap.clientY)>6) tap = null;
    if (points.size === 2) {
      scale = Math.max(1,Math.min(5,scale*gap()/distance));
      distance = gap();
    } else if (!tap) {
      x += e.clientX-prev.clientX;
      y += e.clientY-prev.clientY;
    }
    transform();
  };
  stage.onpointercancel = e => { points.delete(e.pointerId); tap = null; };
  stage.onpointerup = e => {
    points.delete(e.pointerId);
    if (!tap || keys.hidden) return;
    tap = null;
    const el = video.hidden ? image : video;
    const rect = el.getBoundingClientRect();
    const ratio = video.hidden ? image.naturalWidth/image.naturalHeight : video.videoWidth/video.videoHeight;
    const w = Math.min(rect.width,rect.height*ratio), h = w/ratio;
    const nx = (e.clientX-rect.left-(rect.width-w)/2)/w;
    const ny = (e.clientY-rect.top-(rect.height-h)/2)/h;
    if (nx>=0 && nx<1 && ny>=0 && ny<1) post("click", {x:nx,y:ny});
  };
})();
