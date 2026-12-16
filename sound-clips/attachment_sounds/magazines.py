import sys,shutil,subprocess,re,itertools,zlib,os
from pathlib import Path
import numpy as np
from scipy import signal as s
from scipy.io import wavfile
from concurrent.futures import ThreadPoolExecutor
ff=shutil.which('ffmpeg')
if not ff:
    try:
        import imageio_ffmpeg
        ff=imageio_ffmpeg.get_ffmpeg_exe()
    except Exception: sys.exit('FFmpeg missing. Add ffmpeg to PATH or run python -m pip install imageio-ffmpeg')
root=Path(sys.argv[1]).resolve()
out=Path(__file__).resolve().parent
assert root!=out and out.name=='attachment_sounds'
def snapshot():
    return {p:(p.stat().st_size,p.stat().st_mtime_ns) for p in sorted(root.glob('*.wav'))}
before=snapshot()
R=44100
def meter(x):
    a=np.pad(x,(0,max(0,int(R*.4)-len(x))))
    r=subprocess.run([ff,'-nostdin','-hide_banner','-nostats','-f','f32le','-ar',str(R),'-ac','1','-i','pipe:0','-af','ebur128=peak=true:framelog=verbose','-f','null','-'],input=a.astype('<f4').tobytes(),stderr=subprocess.PIPE,check=True).stderr.decode(errors='replace')
    return tuple(float(re.findall(k+r'\s+([-\d.]+)',r)[-1]) for k in ('I:','Peak:'))
assert len(before)==53
notes={a[0]:a[-1] for line in (root/'REPORT.md').read_text(encoding='utf8').splitlines() if len(a:=line.split('|'))==8}
skip={'Coil Shocker':'No separate reload recording'}
rows=[]
pairs=[]
files={}
def stats(x):
    f,w=s.welch(x,R,nperseg=4096)
    b=np.histogram(f,[20,200,1000,4000,24001],weights=w)[0]
    return np.sum(f*w)/w.sum(),100*b/b.sum()
def layer(x,e):
    return x*np.sqrt(e/np.sum(x*x))
def process(p):
    n=p.stem
    if not notes[n].startswith('Appears complete'):
        skip[n]=notes[n]
        return
    rate,a=wavfile.read(p)
    assert rate==44100 and a.ndim==1 and a.dtype==np.int16
    if a.min()==-32768 or a.max()==32767:
        skip[n]='PCM rail hit'
        return
    x=a/32768.
    floor=np.percentile(np.mean(x[:len(x)//960*960].reshape(-1,960)**2,axis=1),10)
    if floor>0.0031623*max(abs(x))**2:
        skip[n]='Sustained floor above -25 dB relative to peak'
        return
    e=np.sum(x*x)
    rng=np.random.default_rng(zlib.crc32(n.encode()))
    fade_len=round(R*.01)
    t=np.arange(round(R*.25))/R
    click=s.sosfilt(s.butter(3,950,fs=R,output='sos'),rng.normal(size=len(t)))*np.exp(-t/.012)
    tone=np.sin(2*np.pi*(165*t+4*(1-np.exp(-t/.045))))*np.exp(-t/.060)*(1-np.exp(-t/.002))
    clunk=layer(tone,.145*e)+layer(click,.012*e)
    clunk[-fade_len:]*=np.linspace(1,0,fade_len)
    t=np.arange(round(R*.28))/R
    high=stats(x)[1][3]<stats(x)[1][2]
    noise=s.sosfilt(s.butter(4,[4200,5000] if high else [2000,3100],fs=R,btype='bandpass',output='sos'),rng.normal(size=len(t)))
    ring=noise+sum(.36*np.sin(2*np.pi*f*t) for f in ((4391,4327,4681) if high else (2099,2281,2821)))
    env=sum(np.where(t>d,np.exp(-(t-d)/.039)*(1-np.exp(-np.maximum(t-d,0)/.001)),0) for d in (0,.033,.078,.126))
    rattle=layer(ring*env,.078*e)
    data={}
    for kind,ms in [('base',0),('extended-mag',190),('drum',280)]:
        y=np.pad(x,(0,round(R*ms/1000)))
        if ms:
            start=len(x)-round(R*.06)
            y[start:start+len(clunk)]+=clunk
            if ms==280:y[len(x):]+=rattle
            fade=np.ones(len(y))
            fade[-fade_len:]=np.linspace(1,0,fade_len)
            y=(y-np.sum(y*fade)/fade.sum())*fade
            gain=min(1,.884/max(abs(y)))
            for _ in range(5):
                pcm=np.rint(y*gain*32768).astype(np.int16)
                z=pcm/32768.
                lu,tp=meter(z)
                if tp<-.5 and abs(lu-base)<=1.9:break
                gain=min(.884/max(abs(y)),gain*10**(min(-.7-tp,base-lu)/20))
            if tp>=-.5 or abs(lu-base)>2:raise ValueError((n,kind,lu,base,tp))
            y=z
            files[out/f'{n}_{kind}.wav']=pcm
        else:
            lu,tp=meter(y); base=lu

        c,b=data[kind]=stats(y)
        pk=20*np.log10(max(abs(y)))
        dc=abs(y.mean())
        if ms:assert pk<=-1 and dc<1e-6
        rows.append((n,ms,f'{n}|{kind}|{len(y)/(R/1000):.4f}|{len(y)/(R/1000)-len(a)/44.1:.6f}|{pk:.3f}|{tp:.1f}|{lu:.1f}|{c:.2f}|{dc:.3g}|'+ '|'.join(f'{v:.3f}' for v in b)))
    for i,j in itertools.combinations(data,2):
        h=abs(data[i][0]-data[j][0])
        v=sum(abs(data[i][1]-data[j][1]))/2
        pairs.append((max(h/100,v/3),n,i,j,h,v))
with ThreadPoolExecutor(5) as pool:list(pool.map(process,before))
assert snapshot()==before
print([p for p in sorted(pairs) if p[0]<1][:5],len(files))
assert min(pairs)[0]>=1
for p,a in files.items():
    wavfile.write(p,R,a)
    rate,z=wavfile.read(p)
    assert rate==R and np.array_equal(a,z) and z.dtype==a.dtype
assert snapshot()==before
excluded=[f'- {n} — {reason}' for n,reason in sorted(skip.items())]
report=['# Magazine measurements','',f'{len(files)//2} extended-mag and {len(files)//2} drum WAVs. All 53 source sizes and modification timestamps (ns) matched before and after. PCM readback matched. Measurements only, no listening test.',
'','Python NumPy/SciPy layering, 44.1 kHz mono PCM16 matching base clips. FFmpeg ebur128 integrated LUFS and true peak. DC is absolute sample mean relative to full scale. Added time uses original frame count. Welch power centroid and band percentages below.','',
'Gun|Variant|ms|Added ms|Peak dBFS|dBTP|LUFS|Hz|DC|20-200|200-1k|1-4k|4k+','|'.join(['---']*13)]+[r[2] for r in sorted(rows)]+['','## Pair checks','','Require at least 100 Hz centroid difference or 3 percentage points of band redistribution (half the sum of absolute share changes). Engineering threshold only. No failures.','',
'Gun|A|B|Hz gap|Redistribution pp|Threshold multiple','---|---|---|---|---|---']+[f'{n}|{i}|{j}|{h:.2f}|{v:.3f}|{q:.3f}' for q,n,i,j,h,v in sorted(pairs)]+['','## Exclusions','','Exclude all flagged takes, any PCM rail hit or 10th percentile 20 ms RMS above -25 dB relative to peak.','']+excluded
(out/'EXTENDED-MAG-REPORT.md').write_text('\n'.join(report)+'\n',encoding='utf8')


