"""Extend the frozen Firefox smoke in a disposable copy with draw and pose checks."""
import hashlib
from pathlib import Path
import sys


probe = '''
        assert status["views"]==3
        run("""
          const axes=()=>Array.from(document.querySelectorAll('canvas'),canvas=>
            Array.from(canvas.parentElement.querySelectorAll('line[x1="50"][y1="50"]'),
                a=>[+a.getAttribute('x2'),+a.getAttribute('y2')]));
          window.readViews=()=>({axes:axes(),draws:draws.slice(),errors:errors.slice(),
              alerts:document.querySelectorAll('[role=alert]').length});
          const errors=[],draws=[0,0,0];
          window.addEventListener('error',()=>errors.push('error'));
          window.addEventListener('unhandledrejection',()=>errors.push('rejection'));
          const proto=WebGL2RenderingContext.prototype,draw=proto.drawElementsInstanced;
          proto.drawElementsInstanced=function(...args){
            const result=draw.apply(this,args);
            const index=Array.from(document.querySelectorAll('canvas')).indexOf(this.canvas);
            if(index>=0)draws[index]++;
            return result;
          };
          document.querySelector('canvas').focus();
          window.stepView=key=>{
            const canvas=document.querySelector('canvas');
            if(document.activeElement!==canvas)throw Error('missing focus');
            canvas.dispatchEvent(new KeyboardEvent('keydown',{key,bubbles:true,cancelable:true}));
          };
        """)
        initial=run("return readViews()")
        print("initial",initial,flush=True)
        assert list(map(len,initial["axes"]))==[3,3,3]
        assert not initial["errors"] and not initial["alerts"]
        before=initial
        for key in ["ArrowRight","Home"]*3:
            run("stepView("+json.dumps(key)+")")
            observed=request(session+"/execute/async",{"script":"""
              const finish=arguments[arguments.length-1];
              let remaining=12;
              function frame(){
                if(--remaining>0)requestAnimationFrame(frame);
                else finish(readViews());
              }
              requestAnimationFrame(frame);
            ""","args":[]})
            print(key,observed,flush=True)
            assert not observed["errors"] and not observed["alerts"]
            assert observed["draws"][0]>before["draws"][0]
            assert observed["axes"][1:]==initial["axes"][1:]
            assert (observed["axes"][0]==initial["axes"][0])==(key=="Home")
            before=observed
        print("verified three orbit and Home cycles before shutdown",flush=True)
'''


if __name__ == "__main__":
    if not __debug__ or len(sys.argv)!=2:
        sys.exit("Run from the exported viewport: python3 -B SCRIPT NEW_OUTPUT.py")
    source=Path("tests/attended.py").read_bytes()
    assert hashlib.sha256(source).hexdigest()=="be539c6a9334dd1db2d272558da0ca9192b72959a2375fbaf9007746bb1c7f43"
    text=source.decode()
    start=text.index('        run("document.querySelector')
    end=text.index("    finally:",start)
    updated=text[:start]+probe+text[end:]
    compile(updated,sys.argv[1],"exec")
    with Path(sys.argv[1]).open("x") as f:
        f.write(updated)
