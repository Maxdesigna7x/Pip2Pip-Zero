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
 let ended=false,ready=false,reader,stream,poll,inFlight=false,last=0,refresh=false;
 function stop(){
   if(ended)return;
   ended=true;delete globalThis.closePipZero;
   controller.abort();clearInterval(poll);
   reader?.cancel().catch(()=>{});stream?.getTracks().forEach(t=>t.stop());port.disconnect();
 }
 globalThis.closePipZero=stop;
 on(window,'pagehide',stop);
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
   return {a:video.videoWidth/video.videoHeight,cc,subs:cc?text:'',paused:video.paused,currentTime:video.currentTime,
     duration:video.duration,volume:video.volume,muted:video.muted,yt:!!yt};
 }
 function update(){if(ready&&!ended)send({video:status()})}
 function snap(source,force=false){
   if(ended||!ready||video.readyState<2)return;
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
       try{snap(value)}finally{value.close()}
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
     case 'ready':start();return;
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
