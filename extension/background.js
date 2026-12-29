let active;
chrome.runtime.onConnect.addListener(port=>{
  if(port.name!=='pip2pip'||port.sender.id!==chrome.runtime.id||port.sender.frameId!==0)return;
  active?.stop();
  const host=chrome.runtime.connectNative('com.pip2pip.zero');
  let done=false;
  function stop(){
    if(done)return;
    done=true;
    port.disconnect();host.disconnect();
    if(active?.stop===stop)active=null;
  }
  active={stop,tab:port.sender.tab.id};
  port.onMessage.addListener(m=>{if(!done)host.postMessage(m)});
  host.onMessage.addListener(m=>{
    if(done)return;
    if(m.op==='returnToTab'){
      const tabId=port.sender.tab.id;
      // Look up the current window in case the tab has moved since launch.
      chrome.tabs.update(tabId,{active:true})
        .then(tab=>chrome.windows.update(tab.windowId,{focused:true}))
        .then(stop,()=>{if(!done)port.postMessage({op:'returnFailed'})});
      return;
    }
    if(m.op==='ready'&&m.url){
      active.key=crypto.randomUUID();
      active.url=m.url;
      port.postMessage({op:'ready',key:active.key});
    }else port.postMessage(m);
  });
  port.onDisconnect.addListener(stop);
  host.onDisconnect.addListener(()=>{
    const err=chrome.runtime.lastError;
    if(err&&!done)port.postMessage({op:'error',message:err.message});
    stop();
  });
});
chrome.action.onClicked.addListener(async({id:tabId})=>{
  try{
    await chrome.action.setBadgeText({tabId,text:''});
    await chrome.action.setTitle({tabId,title:'Pip2Pip Zero · Abrir o cerrar'});
    await chrome.scripting.executeScript({target:{tabId},files:['desktop.js']});
  }catch(e){
    await chrome.action.setBadgeText({tabId,text:'!'});
    await chrome.action.setTitle({tabId,title:e.message});
  }
});

chrome.runtime.onMessage.addListener((m,sender,respond)=>{
  if(sender.url===chrome.runtime.getURL('bridge.html')&&sender.tab?.id===active?.tab&&active?.key&&m.claim===active.key){
    delete active.key;
    respond(active.url);
  }
});
