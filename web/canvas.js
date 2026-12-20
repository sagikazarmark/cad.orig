export const metrics=window.metrics={frames:0,mounts:0,cleanup:0};
const el=id=>document.getElementById(id);
let live,packet;
export function update(data){packet=data;live?.replace?.()}
function compass(axes){
 const c=el('axes').getContext('2d');c.clearRect(0,0,100,100);c.font='bold 13px sans-serif';
 for(let i=0;i<3;i++){
  const x=axes[2*i],y=axes[2*i+1];c.fillStyle=c.strokeStyle=['#ff8174','#96dc7d','#66bfff'][i];
  c.beginPath();c.moveTo(50,50);c.lineTo(50+x*31,50+y*31);c.stroke();c.fillText('XYZ'[i],46+x*43,54+y*43);
 }
}
export function setup(View){
 window.unmount=()=>{live?.stop();live=null};
 window.fit=()=>live?.reset?.();
 window.mount=async fixed=>{
  metrics.ui??=performance.now();metrics.mounts++;
  const canvas=el('scene'),controller=new AbortController(),{signal}=controller;
  let view,frame,observer,drag;
  const clear=()=>el('selection').textContent='None';
  const stop=()=>{controller.abort();observer?.disconnect();cancelAnimationFrame(frame);view?.free();view=null;metrics.cleanup++};
  const slot=live={stop,revision:fixed?0:null};el('gpu').textContent='';clear();
  const error=e=>{if(!signal.aborted){el('gpu').textContent=String(e);console.warn(e.stack||e)}};
  try{
   view=await View.create(canvas,fixed);if(signal.aborted){view.free();return}
   function draw(){
    frame=0;const w=Math.round(canvas.clientWidth*devicePixelRatio),h=Math.round(canvas.clientHeight*devicePixelRatio);
    if(!w||!h)return;
    if(canvas.width!==w||canvas.height!==h){canvas.width=w;canvas.height=h}
    try{
     const t=performance.now();const axes=view.draw(w,h);metrics.submit=performance.now()-t;
      compass(axes);canvas.classList.add('ready');metrics.frames++;metrics.last=performance.now();
      if(slot.revision){metrics.live??=metrics.last;metrics.frameRevision=slot.revision}
      else metrics.fixed??=metrics.last;
    }catch(e){error(e)}
   }
   function dirty(){if(slot.revision!==null)frame||=requestAnimationFrame(draw)}
   slot.reset=()=>{view.reset();dirty()};
   slot.replace=()=>{try{
    const t=performance.now();metrics.triangles=view.replace(packet.bytes,!!packet.stress);metrics.upload=performance.now()-t;
    slot.revision=packet.revision;clear();dirty();
   }catch(e){error(e)}};
   // CAD can finish before GPU initialization, or while the panel is unmounted.
   if(!fixed&&packet)slot.replace();
   observer=new ResizeObserver(dirty);observer.observe(canvas);
   function dpi(){matchMedia(`(resolution: ${devicePixelRatio}dppx)`).addEventListener('change',dpi,{once:true,signal});dirty()}
   dpi();
   const on=(name,fn)=>canvas.addEventListener(name,fn,{signal});
   on('pointerdown',e=>{canvas.setPointerCapture(e.pointerId);drag={x:e.clientX,y:e.clientY,dist:0,pan:e.shiftKey||e.button!==0}});
   on('pointermove',e=>{if(!drag)return;const x=e.clientX-drag.x,y=e.clientY-drag.y;drag.dist+=Math.hypot(x,y);drag.x=e.clientX;drag.y=e.clientY;
    if(canvas.clientHeight){view.drag(x/canvas.clientHeight,y/canvas.clientHeight,drag.pan);dirty()}});
   on('pointercancel',()=>drag=null);
   on('pointerup',e=>{if(drag&&drag.dist<4){const r=canvas.getBoundingClientRect();el('selection').textContent=view.pick((e.clientX-r.left)/r.width,(e.clientY-r.top)/r.height)||'None';dirty()}drag=null});
   on('wheel',e=>{e.preventDefault();view.zoom(e.deltaY);dirty()});
   on('webglcontextlost',()=>error('WebGL context lost. Remount viewport.'));
  }catch(e){error(e)}
 };
}
