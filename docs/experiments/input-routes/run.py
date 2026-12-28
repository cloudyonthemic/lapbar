"""Which kinds of simulated input can an event tap see and stop? Run ./run.sh watch, then ./run.sh drop."""
import subprocess,time,re,sys,os,signal
mode=sys.argv[1]
W=('hid','session','pid','annot')
d=subprocess.Popen(['./dummy'],stdout=open('d.log','w'));time.sleep(1.2)
P,X,Y=re.search(r'pid=(\d+) x=(\d+) y=(\d+)',open('d.log').read()).groups()
taps={w:subprocess.Popen(['./tap',w,P,mode],stdout=open(f't_{w}.log','w')) for w in W};time.sleep(.7)
L=['d.log']+[f't_{w}.log' for w in taps]
pos={f:os.path.getsize(f) for f in L}
def new(f):
    s=open(f).read()[pos[f]:];pos[f]=os.path.getsize(f);return s
print(f'{mode:22} sent  hidTap sessTap pidTap annotTap dummyGotEvent dummyPressed  pidOK')
for name,n in [('axpress',5),('axvalue',1),('pid',30),('skylight',30),('keypid',30),('keyhid',15),('keyhid spoof',10),('hid',6),('hid spoof hidsrc',3),('session',3)]+([('annotated',3)] if mode=='drop' else []):
    for f in L:new(f)
    m,*x=name.split();sent=0;pids=set();skip=0
    for i in range(n):
        o=subprocess.run(['./agent',m,P,X,Y,*x],capture_output=True,text=True).stdout
        a=re.search(r'AGENT pid=(\d+)',o)
        if a:sent+=1;pids.add(a[1])
        else:skip+=1
    time.sleep(.4)
    c=[];ok=True
    for f in L[1:]:
        s=new(f);r=re.findall(r'type=(?:1|10) pid=(\d+)',s);c.append(len(r));ok&=all(p in pids for p in r)
    s=new('d.log')
    print(f'{name:22}{sent:5}{c[0]:8}{c[1]:8}{c[2]:7}{c[3]:7}{len(re.findall("RECV",s)):14}{len(re.findall("PRESSED",s)):13}   {ok}  skipped={skip}',flush=True)
for t in taps.values():t.send_signal(signal.SIGTERM)
time.sleep(.4)
for w in taps:print([l for l in open(f't_{w}.log') if 'HARDWARE' in l or 'DISABLED' in l])
d.kill()
