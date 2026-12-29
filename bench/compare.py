"""Replay the same Native Messaging frames for both hosts on a live display."""
import argparse,base64,io,json,os,pathlib,select,statistics,struct,subprocess,time
from PIL import Image
from time import perf_counter as clock
from statistics import median
P=pathlib.Path
def frames():
    raw=subprocess.check_output(['ffmpeg','-v','error','-f','lavfi','-i','testsrc2=size=960x540:rate=30','-frames:v','60','-threads','1','-pix_fmt','rgb24','-f','rawvideo','-'])
    size=960*540*3
    for i in range(60):
        f=io.BytesIO()
        Image.frombytes('RGB',(960,540),raw[i*size:(i+1)*size]).save(f,'JPEG',quality=87)
        msg=dict(frame='data:image/jpeg;base64,'+base64.b64encode(f.getvalue()).decode(),video=dict(a=16/9,currentTime=i/30,duration=120,paused=False,cc=True,subs='Prueba de subtítulos',volume=0.7,yt=True))
        data=json.dumps(msg,separators=(',',':')).encode()
        yield struct.pack('=I',len(data))+data

def stats(pid):
    p=P('/proc')/str(pid)
    cpu=sum(map(int,(p/'stat').read_text().rsplit(')',1)[1].split()[11:13]))/os.sysconf('SC_CLK_TCK')
    mem=next(int(l.split()[1]) for l in (p/'smaps_rollup').read_text().splitlines() if l.startswith('Pss:'))/1024
    count=1
    for ch in (p/'task').glob('*/children'):
        for c in ch.read_text().split():
            try:
                a,b,n=stats(c)
                cpu+=a;mem+=b;count+=n
            except (OSError,StopIteration):pass
    return cpu,mem,count

def run(exe,packets,seconds):
    start=clock()
    proc=subprocess.Popen([exe],stdin=-1,stdout=-1,bufsize=0)
    def expect(op):
        while True:
            if not select.select([proc.stdout],[],[],8)[0]:raise TimeoutError(op)
            n=struct.unpack('=I',proc.stdout.read(4))[0]
            if json.loads(proc.stdout.read(n))['op']==op:return
    def frame(i):
        s=clock()
        data=packets[i%len(packets)]
        n=proc.stdin.write(data)
        assert n==len(data)
        expect('ack')
        return (clock()-s)*1000
    try:
        expect('ready')
        ready=(clock()-start)*1000
        frame(0)
        first=(clock()-start)*1000
        def feed(duration):
            t=clock();lat=[]
            while clock()-t<duration:
                lat.append(frame(len(lat)))
                time.sleep(max(0,t+len(lat)/30-clock()))
            return lat
        feed(3)
        c0,m0,n=stats(proc.pid)
        s=clock();lat=feed(seconds);dt=clock()-s
        c1,m1,n=stats(proc.pid)
        time.sleep(1)
        c2,_,_=stats(proc.pid);idle=clock();time.sleep(2);c3,_,_=stats(proc.pid)
        return dict(bytes=P(exe).stat().st_size,ready_ms=ready,first_ack_ms=first,processes=n,pss_mib=(m0+m1)/2,cpu_pct=100*(c1-c0)/dt,idle_pct=100*(c3-c2)/(clock()-idle),fps=len(lat)/dt,ack_ms=median(lat),p95_ms=sorted(lat)[int(.95*len(lat))])
    finally:
        proc.stdin.close();proc.wait(timeout=8)

if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('hosts',nargs='+')
    parser.add_argument('--runs',type=int,default=3)
    parser.add_argument('--seconds',type=int,default=6)
    args=parser.parse_args()
    data=list(frames());rows={}
    for i in range(args.runs):
        for exe in args.hosts[::1 if i%2==0 else -1]:
            row=run(exe,data,args.seconds);name=P(exe).name
            rows.setdefault(name,[]).append(row)
            print(json.dumps([name,row]),flush=True)
    print(json.dumps({k:{m:round(median(x[m] for x in v),3) for m in v[0]} for k,v in rows.items()},indent=2))
