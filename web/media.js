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

function jpegFrame(node,width,height) {
  if (!width || !height) throw new Error(t("이 브라우저에서 첨부를 열 수 없습니다."));
  const scale=Math.min(1,1024/Math.max(width,height));
  const canvas=document.createElement("canvas");
  canvas.width=Math.max(1,Math.round(width*scale));
  canvas.height=Math.max(1,Math.round(height*scale));
  canvas.getContext("2d").drawImage(node,0,0,canvas.width,canvas.height);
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

function generatedImage(file) {
  const figure = element("doom-image", "", "generated-image");
  figure.dataset.generatedImage = String(file.id);
  figure.lang = language;
  const image = element("img");
  image.alt = language === "en" ? "Generated image" : "생성한 이미지";
  const path = "/api/generated-images/" + file.id;
  const name = "doom-" + file.id + "." + file.mime.split("/")[1];
  const download = button(language === "en" ? "Download original" : "원본 다운로드",
    () => downloadFile({name}, path));
  const status = element("small", language === "en" ? "Loading preview…" : "미리보기 불러오는 중…");
  image.hidden = true;
  image.onload = () => { image.hidden = false; status.remove(); };
  image.onerror = () => { status.textContent = t("파일을 읽지 못했습니다."); };
  figure.append(status, image, download);
  fetch(path + "/preview", {headers: {Authorization: "Bearer " + state.token}})
    .then(response => {
      if (!response.ok) throw new Error();
      return response.blob();
    })
    .then(blob => {
      if (!figure.isConnected) return;
      figure.imageUrl = URL.createObjectURL(blob);
      image.src = figure.imageUrl;
    })
    .catch(() => { status.textContent = t("파일을 읽지 못했습니다."); });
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
