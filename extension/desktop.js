(()=>{
 if(globalThis.closePipZero){globalThis.closePipZero();return}
 function alertPage(text){
   const msg=document.createElement('div');
   msg.textContent='Pip2Pip Zero · '+text;
   msg.style.cssText='position:fixed;z-index:2147483647;top:22px;right:22px;max-width:440px;border-radius:12px;background:#19191c;color:#fff;font:15px Arial;padding:18px';
   document.documentElement.append(msg);setTimeout(()=>msg.remove(),6000);
 }
 const area=v=>v.clientWidth*v.clientHeight;
 const video=[...document.querySelectorAll('video')].filter(v=>v.videoWidth&&v.readyState)
  .sort((a,b)=>Number(a.paused)-Number(b.paused)||area(b)-area(a))[0];
 if(!video)return alertPage('Reproduce un vídeo en la pestaña y vuelve a intentarlo.');
 const yt=video.closest('.html5-video-player,#movie_player');
 const canvas=document.createElement('canvas'),ctx=canvas.getContext('2d',{alpha:false});
 const port=chrome.runtime.connect({name:'pip2pip'});
 const controller=new AbortController();
 const on=(el,ev,cb)=>el.addEventListener(ev,cb,{signal:controller.signal});
 let pipe=false,ended=false,ready=false,reader,stream,poll,inFlight=false,last=0,refresh=false;
 function stop(){
   if(ended)return;
   ended=true;delete globalThis.closePipZero;
   channel?.close();bridge?.remove();controller.abort();clearInterval(poll);
   reader?.cancel().catch(()=>{});stream?.getTracks().forEach(t=>t.stop());port.disconnect();
 }
 globalThis.closePipZero=stop;
 on(window,'pagehide',stop);
 // A window stream would follow the newly selected tab. Switch back to
 // the original video track as soon as Chrome hides the source document.
 on(document,'visibilitychange',()=>{if(pipe&&document.hidden)send({releaseSurface:true})});
 port.onDisconnect.addListener(()=>{void chrome.runtime.lastError;stop()});
 const send=m=>{if(!ended)port.postMessage(m)};
 const notice=notice=>send({notice});
 const ccButton=()=>yt?.querySelector('.ytp-subtitles-button');
 let track;
 function status(){
   const btn=ccButton();
   track=[...video.textTracks].find(t=>['captions','subtitles'].includes(t.kind)&&t.mode==='showing');
   const lines=yt?.querySelectorAll('.ytp-caption-window-container .caption-visual-line');
   const cc=btn?btn.getAttribute('aria-pressed')==='true':!!track;
   const text=track?[...(track.activeCues||[])].map(c=>c.text).join('\n'):
    (lines?.length?[...lines].map(l=>l.textContent).join('\n'):[...(yt?.querySelectorAll('.ytp-caption-segment')||[])].map(l=>l.textContent).join(' '));
   return {a:video.videoWidth/video.videoHeight,cc,subs:cc&&!pipe?text:'',paused:video.paused,currentTime:video.currentTime,
     duration:video.duration,volume:video.volume,muted:video.muted,yt:!!yt};
 }
 function update(){if(ready&&!ended)send({video:status()})}
 function snap(source,force=false){
   if(pipe||ended||!ready||suspended||video.readyState<2)return;
   if(inFlight){refresh ||= force;return}
   const now=performance.now();
   if(!force&&now-last<24)return;
   last=now;
   const scale=Math.min(1,960/video.videoWidth,720/video.videoHeight);
   const w=Math.round(video.videoWidth*scale),h=Math.round(video.videoHeight*scale);
   if(canvas.width!==w||canvas.height!==h){canvas.width=w;canvas.height=h}
   try{
     ctx.drawImage(source,0,0,w,h);
     const frame=canvas.toDataURL('image/jpeg',.87);
     inFlight=true;send({frame,video:status()});
   }catch(e){
     alertPage('Chrome no permite leer este vídeo. Prueba otro vídeo sin protección.');stop();
   }
 }
 let suspended=false,bridge,channel,connected=false,pending=0,previous=-Infinity;
 function connect(key){
   if(!key)return;
   bridge=document.createElement('iframe');
   bridge.hidden=true;
   bridge.src=chrome.runtime.getURL('bridge.html');
   const {port1,port2}=new MessageChannel();
   channel=port1;
   channel.onmessage=e=>{connected=e.data===true;pending=0};
   bridge.onload=()=>bridge.contentWindow.postMessage({pipKey:key},chrome.runtime.getURL('/'),[port2]);
   document.documentElement.append(bridge);
 }
 // Average 2×2 blocks in the original YUV planes before IPC. Keep the U and V
 // channels separate for both interleaved NV12 and planar I420.
 function half(src,w,h,nv){
   const size=w*h;
   const out=new Uint8Array(8+size*3/8);
   out.set([w/2,w>>9,h/2,h>>9,src[4],src[5]]);
   // Two independent 16-bit accumulators in each 32-bit word.
   const words=new Uint32Array(src.buffer,8);
   const pairs=new Uint16Array(out.buffer,8);
   const mask=0x00ff00ff;
   let k=0;
   function plane(begin,stride,rows,interleaved){
     const step=stride/4;
     for(let row=0;row<rows;row+=2){
       const p=begin/4+row*step;
       for(let i=p;i<p+step;i++){
         const a=words[i],b=words[i+step];
         const lo=(a&mask)+(b&mask),hi=((a>>>8)&mask)+((b>>>8)&mask);
         if(interleaved){
           pairs[k++]=(((lo&65535)+(lo>>>16)+2)>>>2)|((((hi&65535)+(hi>>>16)+2)>>>2)<<8);
         }else{
           const avg=(lo+hi+0x20002)>>>2;
           pairs[k++]=(avg&255)|((avg>>>8)&0xff00);
         }
       }
     }
   }
   plane(0,w,h,false);
   if(nv)plane(size,w,h/2,true);
   else{plane(size,w/2,h/2,false);plane(size*1.25,w/2,h/2,false)}
   return out;
 }
 let scratch,targetWidth=640,targetHeight=360;
 async function deliver(frame){
   if(suspended)return;
   const format=frame.format;
   const w=frame.visibleRect.width,h=frame.visibleRect.height;
   if(!connected||!['NV12','I420'].includes(format)||w>3840||h>2160||w%2||h%2||((w>1920||h>1080)&&(w%8||h%4))){
     snap(frame);return;
   }
   if(pending>=2){
     if(performance.now()-last>1000){connected=false;snap(frame)}
     return;
   }
   const t=frame.timestamp;
   if(t>previous&&t-previous<15000)return;
   previous=t;
   const n=w*h;
   const scale=w%8===0&&h%4===0&&((w>=2*targetWidth&&h>=2*targetHeight)||(w>1920||h>1080));
   const bytes=scale&&scratch?.length===8+n*1.5?scratch:new Uint8Array(8+n*1.5);
   scratch=scale?bytes:null;
   const nv=format==='NV12';
   bytes.set([w,w>>8,h,h>>8,+nv,+(frame.colorSpace.matrix==='bt709'),0,0]);
   const layout=[{offset:0,stride:w},{offset:n,stride:nv?w:w/2}];
   if(!nv)layout.push({offset:n+n/4,stride:w/2});
   try{
     await frame.copyTo(bytes.subarray(8),{layout});
     if(ended)return;
     const packet=scale?half(bytes,w,h,nv):bytes;
     channel.postMessage(packet.buffer,[packet.buffer]);pending++;last=performance.now();
   }catch{snap(frame)}
 }
 async function start(){
   ready=true;snap(video,true);
   if(ended)return;
   try{
     stream=video.captureStream();
     const t=stream.getVideoTracks()[0];
     stream.getAudioTracks().forEach(a=>a.stop());
     reader=new MediaStreamTrackProcessor({track:t}).readable.getReader();
     while(!ended){
       const {value,done}=await reader.read();
       if(done)break;
       try{await deliver(value)}finally{value.close()}
     }
   }catch{}
   if(!ended){
     const loop=()=>{if(!ended){snap(video);video.requestVideoFrameCallback(loop)}};
     loop();
   }
 }
 function syncSubs(){update()}
    function captions(){
      const btn=ccButton();
      if(btn&&!btn.disabled&&btn.getAttribute('aria-disabled')!=='true')btn.click();
      else {
        const t=track||[...video.textTracks].find(t=>['captions','subtitles'].includes(t.kind));
        if(!t)return notice('Subtítulos no disponibles');
        t.mode=track?'disabled':'showing';
      }
      syncSubs();
    }
    // Read YouTube's current menu each time. Its nodes can be replaced between clicks.
    const delay=ms=>new Promise(resolve=>setTimeout(resolve,ms));
    async function waitFor(read){
      for(let i=0;i<20&&!ended;i++){
        const result=read();if(result)return result;
        await delay(55);
      }
      throw Error('No se pudo leer la calidad');
    }
    const clean=el=>el.textContent.replace(/\s+/g,' ').trim();
    const resolution=/\d{3,4}[pi]/i;
    let busy=false;
    async function withQualityMenu(select){
      const settings=yt.querySelector('.ytp-settings-button');
      if(!settings)throw Error('Sin ajustes');
      const menu=()=>yt.querySelector('.ytp-settings-menu');
      const visible=()=>menu() && getComputedStyle(menu()).display!=='none' && menu().getAttribute('aria-hidden')!=='true';
      if(visible())settings.click();
      settings.click();
      try{
        const entry=await waitFor(()=>{
          if(!visible())return;
          return [...menu().querySelectorAll('.ytp-menuitem')].find(item=>
            resolution.test(item.querySelector('.ytp-menuitem-content')?.textContent||'')||
            /^(calidad|quality|qualité|qualität|qualità|qualidade)$/i.test(clean(item.querySelector('.ytp-menuitem-label')||item)));
        });
        entry.click();
        const items=await waitFor(()=>{
          const choices=[...menu().querySelectorAll('[role="menuitemradio"]')];
          if(choices.some(el=>resolution.test(clean(el))))return choices;
        });
        const options=items.map(el=>({el,label:clean(el.querySelector('.ytp-menuitem-label')||el),checked:el.getAttribute('aria-checked')==='true'}));
        if(select){
          const choice=options.find(o=>o.label===select);
          if(!choice)throw Error('Calidad no disponible');
          choice.el.click();
        }
        return options;
      }finally{if(visible())settings.click()}
    }
 port.onMessage.addListener(async m=>{
   switch(m.op){
     case 'returnFailed':notice('No se pudo volver a la pestaña');return;
     case 'pipe':
       pipe=true;ready=true;
       if(document.hidden)send({releaseSurface:true});
       else update();
       return;
     case 'ready':pipe=false;connect(m.key);start();return;
     case 'visible':suspended=!m.visible;if(!suspended)snap(video,true);return;
     case 'size':targetWidth=m.w;targetHeight=m.h;return;
     case 'rendered':pending=Math.max(0,pending-1);return;
     case 'ack':inFlight=false;if(refresh){refresh=false;snap(video,true)}return;
     case 'error':alertPage('Ejecuta instalar.sh y recarga la extensión. '+m.message);stop();return;
     case 'toggle':if(video.paused)video.play().catch(()=>notice('Dale al play en Chrome'));else video.pause();break;
     case 'mute':if(!video.volume){video.volume=.5;video.muted=false}else video.muted=!video.muted;break;
     case 'volume':video.volume=m.v;video.muted=!m.v;break;
     case 'seek':if(Number.isFinite(video.duration))video.currentTime=m.v*video.duration;break;
     case 'skip':video.currentTime=Math.max(0,video.currentTime+m.v);break;
     case 'cc':captions();break;
     case 'quality':
       if(!yt||busy)return;
       busy=true;
       try{
         const options=await withQualityMenu(m.label);
         if(!m.label)send({options:options.map(({label,checked})=>({label,checked}))});
       }catch{notice('Calidad no disponible en este vídeo')}
       finally{busy=false}
       break;
   }
   update();
 });
 for(const ev of ['volumechange','play','pause','timeupdate'])on(video,ev,update);
 for(const ev of ['seeked','loadeddata','resize'])on(video,ev,()=>snap(video,true));
 poll=setInterval(()=>{
   if(!video.isConnected)return stop();
   if(ready&&video.paused)update();
   if(ready&&!video.paused&&performance.now()-last>500)snap(video);
 },350);
})();
