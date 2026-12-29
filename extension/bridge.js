// This page owns the loopback socket. Only the active tab's content script
// receives the single-use capability through the extension service worker.
window.addEventListener('message', async e=>{
  if(e.source!==parent||!e.ports[0]||typeof e.data?.pipKey!=='string')return;
  const channel=e.ports[0];
  const url=await chrome.runtime.sendMessage({claim:e.data.pipKey});
  if(!url)return;
  const socket=new WebSocket(url);
  socket.onopen=()=>channel.postMessage(true);
  socket.onclose=()=>channel.postMessage(false);
  channel.onmessage=({data})=>{
    if(socket.readyState===WebSocket.OPEN&&data instanceof ArrayBuffer)socket.send(data);
  };
});
