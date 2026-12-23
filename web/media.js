"use strict";

const mediaTypes = {
  jpg:"image/jpeg", jpeg:"image/jpeg", png:"image/png", gif:"image/gif", webp:"image/webp",
  heic:"image/heic", heif:"image/heif", avif:"image/avif", mov:"video/quicktime", mp4:"video/mp4", webm:"video/webm", pdf:"application/pdf"
};

function mediaType(file) {
  const type=file.type.toLowerCase();
  const dot=file.name.lastIndexOf(".");
  const ext=file.name.slice(dot+1).toLowerCase();
  if(Object.values(mediaTypes).includes(type))return type;
  return dot>=0 && Object.prototype.hasOwnProperty.call(mediaTypes,ext) ? mediaTypes[ext] : null;
}

function base64File(file) {
  return new Promise((resolve,reject)=>{
    const reader=new FileReader();
    reader.onload=()=>resolve(reader.result.split(",")[1]);
    reader.onerror=()=>reject(new Error(t("파일을 읽지 못했습니다.")));
    reader.readAsDataURL(file);
  });
}

function mediaEvent(node,name,action) {
  return new Promise((resolve,reject)=>{
    const clear=()=>{clearTimeout(timer);node.removeEventListener(name,done);node.removeEventListener("error",fail);};
    const done=()=>{clear();resolve();};
    const fail=()=>{clear();reject(new Error(t("이 브라우저에서 첨부를 열 수 없습니다.")));};
    const timer=setTimeout(fail,15000);
    node.addEventListener(name,done);
    node.addEventListener("error",fail);
    try {action();} catch {fail();}
  });
}

function jpegFrame(node,width,height,limit=1024, skipBlank=false) {
  if (!width || !height) throw new Error(t("이 브라우저에서 첨부를 열 수 없습니다."));
  const scale=Math.min(1,limit/Math.max(width,height));
  const canvas=document.createElement("canvas");
  canvas.width=Math.max(1,Math.round(width*scale));
  canvas.height=Math.max(1,Math.round(height*scale));
  const ctx = canvas.getContext("2d");
  ctx.drawImage(node,0,0,canvas.width,canvas.height);
  if (skipBlank) {
    const pixels = ctx.getImageData(0,0,canvas.width,canvas.height).data;
    if (!pixels.some((value,i) => i % 4 !== 3 && value > 16)) return null;
  }
  return canvas.toDataURL("image/jpeg",0.72).split(",")[1];
}

async function prepareDoomPhoto(file) {
  if (file.size > 20 * 1024 * 1024) throw new Error(t("프로필 사진은 20 MiB 이하로 선택하세요."));
  if (!mediaType(file)?.startsWith("image/")) throw new Error(t("프로필 사진을 저장하지 못했습니다."));
  const url = URL.createObjectURL(file);
  try {
    const image = new Image();
    await mediaEvent(image, "load", () => { image.src = url; });
    const size = Math.min(image.naturalWidth, image.naturalHeight);
    if (!size) throw new Error(t("프로필 사진을 저장하지 못했습니다."));
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 256;
    const context = canvas.getContext("2d");
    context.fillStyle = "#191b28";
    context.fillRect(0, 0, 256, 256);
    context.drawImage(image, (image.naturalWidth - size) / 2, (image.naturalHeight - size) / 2,
      size, size, 0, 0, 256, 256);
    return canvas.toDataURL("image/jpeg", 0.85).split(",")[1];
  } finally {
    URL.revokeObjectURL(url);
  }
}

async function prepareFile(file) {
  const media=mediaType(file);
  const mime=media || file.type || "application/octet-stream";
  const data=await base64File(file);
  if (!media || media === "application/pdf") return {name:file.name,mime,data,frames:[]};
  const url=URL.createObjectURL(file);
  const frames=[];
  let video;
  try {
    if (mime?.startsWith("image/")) {
      const image=new Image();
      await mediaEvent(image,"load",()=>{image.src=url;});
      frames.push(jpegFrame(image,image.naturalWidth,image.naturalHeight));
    } else if(mime?.startsWith("video/")) {
      video=document.createElement("video");
      video.preload="auto";
      video.muted=true;
      video.playsInline=true;
      await mediaEvent(video,"loadeddata",()=>{video.src=url;video.load();});
      if (!Number.isFinite(video.duration) || video.duration<=0) throw new Error(t("영상 길이를 확인할 수 없습니다."));
      for (const fraction of [0.1,0.5,0.9]) {
        await mediaEvent(video,"seeked",()=>{video.currentTime=video.duration*fraction;});
        frames.push(jpegFrame(video,video.videoWidth,video.videoHeight));
      }
    }
    return {name:file.name,mime,data,frames:frames.every(frame=>frame.length<=1024*1024) ? frames : []};
  } catch {
    return {name:file.name,mime,data,frames:[]};
  } finally {
    if (video) {video.removeAttribute("src");video.load();}
    URL.revokeObjectURL(url);
  }
}

customElements.define("doom-image", class extends HTMLElement {
  disconnectedCallback() {
    queueMicrotask(() => {
      if (!this.isConnected && this.imageUrl) URL.revokeObjectURL(this.imageUrl);
    });
  }
});

const rasterAttachment = /^(?:image\/(?:jpeg|png|gif|webp|avif|heic|heif|bmp|x-icon|vnd\.microsoft\.icon))$/i;

function attachmentImagePath(file) {
  const extension = file.name.split(".").pop().toLowerCase();
  if (rasterAttachment.test(file.mime) ||
      (file.name.includes(".") && /^(?:jpe?g|png|gif|webp|avif|hei[cf]|bmp|ico)$/.test(extension))) {
    return "/api/attachments/" + file.id + "/image";
  }
  return null;
}

async function fetchChatMedia(path, signal) {
  const response = await fetch(path, {headers: {Authorization: "Bearer " + state.token}, signal});
  if (!response.ok) throw new Error();
  return response.blob();
}

function openChatImage(path, label, trigger) {
  const dialog = element("dialog", "", "image-overlay");
  dialog.setAttribute("aria-label", label);
  const controller = new AbortController();
  const image = element("img");
  image.alt = label;
  image.hidden = true;
  const status = element("p", language === "en" ? "Loading image…" : "이미지 불러오는 중…");
  status.setAttribute("role", "status");
  const viewport = element("div", "", "image-overlay-viewport");
  viewport.tabIndex = 0;
  const fullSize = language === "en" ? "Actual size" : "원본 크기";
  const fit = language === "en" ? "Fit to screen" : "화면에 맞추기";
  const zoom = button(fullSize, () => {
    const actual = viewport.classList.toggle("actual-size");
    zoom.textContent = actual ? fit : fullSize;
    if (!actual) viewport.scrollTo(0, 0);
  });
  zoom.disabled = true;
  const close = button(t("닫기"), () => dialog.close());
  close.autofocus = true;
  const controls = element("div", "", "image-overlay-controls");
  controls.append(zoom, close);
  viewport.append(status, image);
  dialog.append(controls, viewport);
  dialog.addEventListener("click", event => {
    if (event.target === dialog) dialog.close();
  });
  let url;
  dialog.addEventListener("close", () => {
    controller.abort();
    if (url) URL.revokeObjectURL(url);
    dialog.remove();
    if (trigger.isConnected) trigger.focus({preventScroll:true});
  }, {once:true});
  document.body.append(dialog);
  dialog.showModal();
  image.onload = () => { status.remove(); image.hidden = false; zoom.disabled = false; };
  const showError = () => { status.textContent = t("파일을 읽지 못했습니다."); };
  image.onerror = showError;
  fetchChatMedia(path, controller.signal).then(blob => {
    if (!dialog.open) return;
    url = URL.createObjectURL(blob);
    image.src = url;
  }).catch(error => {
    if (error.name !== "AbortError") showError();
  });
}

function chatImage(key, label, original, preview, download) {
  const figure = element("doom-image", "", "chat-image");
  figure.dataset.chatImage = key;
  const image = element("img");
  image.alt = label;
  const expand = button("", () => openChatImage(original, label, expand));
  expand.className = "chat-image-expand";
  expand.hidden = true;
  expand.setAttribute("aria-label", language === "en" ? "View image: " + label : "이미지 크게 보기: " + label);
  expand.append(image);
  const status = element("small", language === "en" ? "Loading preview…" : "미리보기 불러오는 중…");
  image.onload = () => { expand.hidden = false; status.remove(); };
  const showError = () => { status.textContent = t("파일을 읽지 못했습니다."); };
  image.onerror = showError;
  figure.append(status, expand, download);
  fetchChatMedia(preview).then(blob => {
    if (!figure.isConnected) return;
    figure.imageUrl = URL.createObjectURL(blob);
    image.src = figure.imageUrl;
  }).catch(showError);
  return figure;
}

function attachmentVideoType(file) {
  const extension = file.name.match(/\.(mp4|m4v|mov|webm)$/i)?.[1].toLowerCase();
  if (extension === "mp4" || extension === "m4v") return "video/mp4";
  if (extension === "mov") return "video/quicktime";
  if (extension === "webm") return "video/webm";
  if (file.mime === "video/x-m4v") return "video/mp4";
  return ["video/mp4", "video/quicktime", "video/webm"].includes(file.mime) ? file.mime : null;
}

customElements.define("doom-video", class extends HTMLElement {
  disconnectedCallback() {
    // Chat refreshes move existing players into the new fragment.
    queueMicrotask(() => {
      if (this.isConnected) return;
      this.controller?.abort();
      this.querySelector("video")?.pause();
      if (this.videoUrl) URL.revokeObjectURL(this.videoUrl);
    });
  }
});

function chatVideo(file, type) {
  const figure = element("doom-video", "", "chat-video");
  figure.dataset.chatVideo = file.id;
  const video = element("video");
  video.controls = true;
  video.playsInline = true;
  video.hidden = true;
  video.setAttribute("aria-label", file.name);
  const status = element("small");
  status.setAttribute("role", "status");
  const play = button("", async () => {
    play.disabled = true;
    status.textContent = "";
    figure.localize();
    figure.controller = new AbortController();
    try {
      const blob = await fetchChatMedia("/api/attachments/" + file.id, figure.controller.signal);
      if (!figure.isConnected) return;
      figure.videoUrl = URL.createObjectURL(blob.slice(0, blob.size, type));
      video.src = figure.videoUrl;
      video.hidden = false;
      play.hidden = true;
      // Safari may require a second tap on its native controls after the fetch.
      await video.play().catch(() => {});
    } catch {
      play.disabled = false;
      figure.localize();
      status.textContent = t("파일을 읽지 못했습니다.");
    }
  });
  play.className = "video-play";
  figure.localize = () => {
    play.textContent = play.disabled ? t("영상 불러오는 중…") : "▶ " + t("영상 재생");
    if (video.error) status.textContent = t("재생할 수 없는 영상입니다. 원본을 다운로드하세요.");
  };
  video.onerror = () => {
    video.hidden = true;
    figure.localize();
  };
  figure.localize();
  figure.append(play, video, status);
  return figure;
}

async function downloadFile(file, path = "/api/attachments/" + file.id) {
  try {
    const result=await fetch(path,{headers:{Authorization:"Bearer "+state.token}});
    if (!result.ok) throw new Error(t("파일을 읽지 못했습니다."));
    const url=URL.createObjectURL(await result.blob());
    const a=document.createElement("a");
    a.href=url;a.download=file.name;
    document.body.append(a);a.click();a.remove();
    setTimeout(()=>URL.revokeObjectURL(url),60000);
  } catch(e){notice(e.message);}
}

// Downloads are authenticated whole files. Only decode two visible tiles at once.
const pendingPosters = new Set();
let decodingPosters = 0;
function pumpPosters() {
  while (decodingPosters < 2 && pendingPosters.size) {
    const frame = pendingPosters.values().next().value;
    pendingPosters.delete(frame);
    decodingPosters++;
    frame.loadPoster().catch(() => {
      // Leave the video icon and the full player available for unsupported codecs.
    }).finally(() => {
      decodingPosters--;
      pumpPosters();
    });
  }
}
const posterObserver = new IntersectionObserver(entries => {
  for (const {target, isIntersecting} of entries) {
    if (!target.isConnected || !isIntersecting) pendingPosters.delete(target);
    else pendingPosters.add(target);
  }
  pumpPosters();
});
customElements.define("doom-poster", class extends HTMLElement {
  connectedCallback() {
    if (this.posterSource && !this.querySelector("img")) posterObserver.observe(this);
  }
  disconnectedCallback() {
    posterObserver.unobserve(this);
    pendingPosters.delete(this);
    this.controller?.abort();
  }
  async loadPoster() {
    posterObserver.unobserve(this);
    const {path,type} = this.posterSource;
    const controller = this.controller = new AbortController();
    const blob = await fetchChatMedia(path, controller.signal);
    if (!this.isConnected || controller.signal.aborted) return;
    const video = document.createElement("video");
    const url = URL.createObjectURL(blob.slice(0, blob.size, type));
    video.muted = video.playsInline = true;
    video.preload = "auto";
    const cancel = () => video.dispatchEvent(new Event("error"));
    controller.signal.addEventListener("abort", cancel);
    try {
      // WebKit may return a black frame for detached video elements.
      video.setAttribute("aria-hidden","true");
      this.append(video);
      await mediaEvent(video,"loadeddata",()=>{ video.src=url; video.load(); });
      let frame;
      for (const fraction of [0.1, 0.5, 0.75]) {
        if (Number.isFinite(video.duration) && video.duration > 0) {
          // Seeking can finish before WebKit presents the decoded frame.
          const presented = new Promise(resolve => {
            const timer = setTimeout(resolve, 350);
            video.requestVideoFrameCallback?.(() => {
              clearTimeout(timer);
              resolve();
            });
          });
          await mediaEvent(video,"seeked",()=>{ video.currentTime=video.duration * fraction; });
          await presented;
        }
        if (controller.signal.aborted) return;
        frame = jpegFrame(video,video.videoWidth,video.videoHeight,384,true);
        if (frame) break;
      }
      if (!frame || !this.isConnected || controller.signal.aborted) return;
      const image = new Image();
      image.alt = "";
      image.src = "data:image/jpeg;base64," + frame;
      this.prepend(image);
    } finally {
      controller.signal.removeEventListener("abort",cancel);
      video.remove();
      video.removeAttribute("src");
      video.load();
      URL.revokeObjectURL(url);
    }
  }
});
