(()=>{
 if(globalThis.orbitActive)return;
 globalThis.orbitActive=true;
 const api=globalThis.browser||chrome;
 const call=(op,data)=>api.runtime.sendMessage({op,data});
 let session='',version=0;
 const wait=ms=>new Promise(r=>setTimeout(r,ms));
 const visible=s=>[...document.querySelectorAll(s)].find(e=>e.getClientRects().length);
 async function send(text,id,ver){
 const el=visible('rich-textarea [contenteditable=true],#prompt-textarea,textarea');
 if(!el||el.innerText?.trim()||el.value?.trim())throw Error('Поле чата занято или не найдено');
 el.focus();
 if(el.tagName==='TEXTAREA'){
 Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype,'value').set.call(el,text);
 el.dispatchEvent(new Event('input',{bubbles:true}));
 }else if(!document.execCommand('insertText',false,text))throw Error('Не удалось вставить запрос');
 await wait(400);
 if(ver!==version)return;
 let button;for(let attempt=0;attempt<24;attempt++){if(ver!==version)return;button=visible('button#composer-submit-button,button.send-button,button[data-testid="send-button"],button[aria-label*="Send"],button[aria-label*="Отправить"]');
 if(button&&!button.disabled)break;await wait(150)} if(ver!==version)return; if(button&&!button.disabled)button.click();
 else if(location.hostname==='chat.deepseek.com')el.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',code:'Enter',keyCode:13,bubbles:true,cancelable:true}));
 else throw Error('Кнопка отправки не найдена. Проверьте вкладку.');
 for(let n=0;n<220&&ver===version;n++){
 await wait(650);
 const nodes=document.querySelectorAll('model-response,[data-message-author-role="assistant"],.ds-markdown');
 const t=nodes[nodes.length-1]?.innerText||'';
 const start=t.indexOf('ORB'+id),end=t.indexOf('END'+id,start+19);
 if(start>=0&&end>start+19)return t.slice(start+19,end).trim();
 }
 throw Error('Нет полного ответа. Проверьте вкладку.');
 }
 async function loop(ver){
 while(version===ver){
 const data=await call('poll',session);
 if(!data||data==='DENIED'||data==='OFFLINE')break;
 if(data!=='WAIT'){
 const i=data.indexOf('\n'),id=data.slice(0,i);
 if(!/^[a-f0-9]{16}$/.test(id))break;
 let answer;
 try{answer=await send(data.slice(i+1),id,ver)}catch(e){answer='ERROR '+e.message}
 if(ver===version)await call('reply',session+'\n'+id+'\n'+answer.slice(0,15000));
 }
 await wait(450)
 }}
 api.runtime.onMessage.addListener((m,s,reply)=>{
 (async()=>{
 if(m.stop){version++;if(session)await call('stop',session);session='';return 'Отключено'}
 const key=await call('pair',m.code+'\n'+m.source);
 if(!/^[a-f0-9]{32}$/.test(key))return 'В приложении выберите «Подключить браузер», затем повторите в течение 2 минут. Проверьте разрешение на 127.0.0.1.';
 session=key+'\n'+m.source;loop(++version).catch(()=>{});return 'Подключено • '+m.source;
 })().then(reply).catch(e=>reply(e.message));return true
 });
})();
