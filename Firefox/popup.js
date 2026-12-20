const api=globalThis.browser||chrome;
const state=document.querySelector('#state');
async function connect(stop){
 try{
 const [tab]=await api.tabs.query({active:true,currentWindow:true});
 const source=({'gemini.google.com':'Gemini','chatgpt.com':'ChatGPT','chat.deepseek.com':'DeepSeek'})[new URL(tab.url).hostname];
 if(!source)throw Error('Откройте вкладку поддерживаемого чата');
 const manual=document.querySelector('details').open;
 const code=manual?document.querySelector('input').value.trim():'@auto';
 if(!stop&&manual&&!/^[a-f0-9]{16}$/.test(code))throw Error('Нужны 16 символов кода из приложения. Для подключения без кода сверните поле.');
 if(!stop)await api.scripting.executeScript({target:{tabId:tab.id},files:['client.js']});
 state.textContent=await api.tabs.sendMessage(tab.id,{stop,source,code});
 }catch(e){state.textContent=e.message}
}
document.querySelector('#pair').onclick=()=>connect(false);
document.querySelector('#stop').onclick=()=>connect(true);
