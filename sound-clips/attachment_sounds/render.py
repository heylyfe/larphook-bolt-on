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
assert before
if any("reload" in p.stem.lower() for p in before):sys.exit("Separate reload sources from the shot-only input folder.")
R=44100
parts='suppressor oilcan brake compensator flashhider long-barrel short-barrel match-barrel'.split()
chains=['700 Hz lowpass + tick + hiss','lowpass + tick + 1260 Hz ring + taps','120 Hz highpass + tick + crack + slap','200 Hz highpass + tick + short crack','treble lift + tick + air','96% pitch + tick + bass echo','low trim + tick + snap','early fade + tick + shelf']
def peak(x):return max(abs(x).max(),1e-10)
def unit(x):return x/peak(x)
def db(x):return 20*np.log10(max(x,1e-10))
def stats(x):
    f,p=s.welch(x,R,nperseg=1024)
    p/=p.sum()
    b=np.histogram(f,[0,250,700,1500,2500,4500,7000,24001],weights=p)[0]*100
    return f@p,b,np.searchsorted(np.cumsum(x*x),.95*(x@x))*1000/R
def meter(x):
    a=np.pad(x,(0,max(0,int(R*.4)-len(x))))
    r=subprocess.run([ff,'-nostdin','-hide_banner','-nostats','-f','f32le','-ar',str(R),'-ac','1','-i','pipe:0','-af','ebur128=peak=true:framelog=verbose','-f','null','-'],input=a.astype('<f4').tobytes(),stderr=subprocess.PIPE,check=True).stderr.decode(errors='replace')
    return tuple(float(re.findall(k+r'\s+([-\d.]+)',r)[-1]) for k in ('I:','Peak:'))
def filt(x,f,kind='high',n=3):return s.sosfilt(s.butter(n,f,kind,fs=R,output='sos'),x)
def build(p):
    name=p.stem
    rate,a=wavfile.read(p)
    assert rate==44100 and a.ndim==1 and a.dtype==np.int16
    x=a/32768.
    c,b,d=stats(x)
    tail=db(np.mean(x[-960:]**2)**.5/peak(x))
    why=[]
    if name in ['Wortham W-10','Klose K17 MCD','Zhang Wu Type 9']:why+=['truncated burst']
    if name in ['Hauners H-AT','Hillinger Boomer','Coil Shocker','Deever Tech GLR40']:why+=['uncertain effect isolation (round two)']
    if name in ['Duke 1922','Schlamm DRX']:why+=['censored decay at cut']
    if np.convolve((abs(a.astype(float))>=32767).astype(int),[1,1,1]).max()==3:why+=['3 rail samples']
    if c<350:why+=['muffled']
    if tail>-16:why+=['high residual tail']
    audit=f'{name} | {c:.0f} | {tail:.1f} | '+(', '.join(why) or 'pass')
    if why:return audit,[],[],[]
    n=len(x);t=np.arange(n)/R;u=unit(x)
    def fade(end,start=.65):return np.clip((end-t)/(end*(1-start)),0,1)
    def delay(y,ms):return np.pad(y,(round(R*ms/1000),0))[:n]
    noise=np.random.default_rng(zlib.crc32(name.encode())).normal(size=n)
    def burst(lo,hi,tau):return unit(filt(noise,[lo,hi],'band')*np.exp(-t/tau))
    # Reuse the strongest local upper-mid transient after the initial attack.
    m=filt(u,[2000,3100],'band')
    ms30=round(R*.03); ms90=round(R*.09)
    j=ms30+np.argmax(abs(m[ms30:ms90]))
    half=round(R*.005); span=round(R*.02)
    tick=np.zeros(n);tick[j-half:j-half+span]=np.hanning(span)*m[j-half:j-half+span]
    tick=unit(tick)
    air=burst(2500,6000,.036)
    quiet=unit(filt(u,700,'low',8))+.21*tick+.12*air
    ring=np.sin(2*np.pi*1260*t)*np.exp(-t/.083)
    bright=filt(u,4500)
    deep=filt(np.interp(t*.96,t,u),3000,'low')
    boom=unit(filt(deep,250,'low'))
    L=n/R
    waves=[quiet*fade(min(.4,L),.28),
      (quiet+.47*ring+.17*delay(quiet,35)+.11*delay(quiet,70))*fade(min(.51,L)),
      (filt(u,120)+.09*tick+.53*burst(2100,4700,.023)+.19*delay(u,20))*fade(.80*L),
      (filt(u,200)+.09*tick+.85*burst(3800,6800,.013))*np.exp(-t/.059)*fade(.52*L),
      u+.045*tick+.24*bright+.085*burst(6800,10500,.04),
      deep+.07*tick+.3*boom+.23*delay(boom,90),
      (u-.38*filt(u,150,'low',1)+.08*tick+.55*burst(6500,9800,.02))*np.exp(-t/.18)*fade(.7*L),
      (u+.06*tick+.12*bright+.13*burst(3200,4300,.03))*fade(.70*L,.55)]
    # Increase air only as needed to distinguish the two same-level renders.
    reference=max(stats(waves[k])[0] for k in (1,7))
    for amount in np.arange(.09,.71,.025):
        waves[4]=u+.045*tick+.24*bright+amount*burst(6800,10500,.04)
        if stats(waves[4])[0]>reference+160:break
    lu,tp=meter(x)
    def row(label,y,l,h,chain):
        C,B,D=stats(y)
        return (label,C,B,D,f'{name} | {label} | {n} / {1000*L:.2f} | {db(peak(y)):.2f} | {h:.1f} | {l:.1f} | {C:.1f} | {abs(y.mean()):.2e} | {D:.1f} | {chain}',abs(y.mean()))
    base=row('base',x,lu,tp,'resampled reference')
    rows=[base];drops=[];pairs=[]
    for i,(part,w,delta) in enumerate(zip(parts,waves,[-9,-6,4.5,2.4,0,1.7,3.4,0])):
        env=np.minimum(1,(n-1-np.arange(n))/round(R*.01))
        w=w*env
        if i==2:w=np.tanh(w*1.35)
        gain=.8/peak(w)
        cap=.875
        for attempt in range(8):
            v=w*gain
            for _ in range(5):
                y=np.clip(v,-cap,cap)
                v-=env*y.sum()/env.sum()
            y=np.round(y*32768)/32768
            l,h=meter(y)
            err=lu+delta-l
            if h>=-.5:cap*=10**((-.8-h)/20)
            elif abs(err)<=.14:break
            gain*=10**(err/20)
        r=row(part,y,l,h,chains[i])
        reason=''
        if abs(err)>.21 or h>=-.5 or r[5]>1e-5:reason='level/DC'
        if i==4 and r[1]<=c:reason='brightness'
        if i==6 and r[3]>=d:reason='decay'
        if i==3 and r[3]>=next((q for q in rows if q[0]=='brake'),base)[3]:reason='decay'
        checks=[]
        for old in rows[1:]:
            dc=abs(r[1]-old[1]);tv=abs(r[2]-old[2]).sum()/2
            score=max(dc/120,tv/5)
            if part in (parts[1],parts[4]) and old[0] in parts[:2]:score=min(dc/120,tv/5)
            if score<1:reason=f'close to {old[0]} {dc:.1f} Hz {tv:.2f} pp'
            checks.append((score,name,old[0],part,dc,tv))
        if reason:drops.append(name+' '+part+' '+reason);continue
        rows.append(r);pairs.extend(checks)
        wavfile.write(out/(name+'_'+part+'.wav'),R,(y*32768).astype('<i2'))
    return audit,rows,drops,pairs

with ThreadPoolExecutor(6) as pool: results=list(pool.map(build,before))
assert snapshot()==before
from collections import Counter
pairs=sorted(z for a,b,c,d in results for z in d)
drops=[z for a,b,c,d in results for z in c]
rows=[r for a,b,c,d in results for r in b]
counts=Counter(r[0] for r in rows)
skip=[a for a,b,c,d in results if not b]
nearest={}
for score,name,left,right,hz,tv in pairs:
    for part in (left,right):nearest.setdefault((name,part),score)
rank=sorted(nearest,key=nearest.get)
def ranking(keys):
    return ['- '+ ' / '.join(k)+f' ({nearest[k]:.2f} times threshold). '+dict(zip(parts,['Check tick balance','Check ring decay','Check slap level','Check crack duration','Check air level','Check bass sustain','Check snap level','Check fade timing']))[k[1]]+' in a listening pass.' for k in keys]
report=['# Bolt-On audio measurements','',f'{len(before)} original sizes and modification times unchanged. {len(skip)} excluded. {len(nearest)} variants. No listening test.',str(dict(counts)),'','See EXTENDED-MAG-REPORT.md for separate reload measurements.','','Suppressor **muffled**, oilcan **tinny**, flashhider **bright**. Median centroids and corresponding median share above 4.5 kHz follow.']
for part in parts[:2]+[parts[4]]:
    group=[r for r in rows if r[0]==part]
    report.append(f'- {part} {np.median([r[1] for r in group]):.0f} Hz, {np.median([sum(r[2][-2:]) for r in group]):.2f}%')
report+=['',f'Maximum absolute output mean {max(r[5] for r in rows if r[0]!="base"):.3g}. D95 is time to 95% cumulative energy. FFmpeg EBU R128 uses trailing silence to 400 ms for short measurements only. Peak and true peak in dBFS and dBTP.','',
'## Input audit','Last 20 ms RMS relative to peak. Reject above -16 dB, runs of three rail samples, centroid below 350 Hz or flagged isolation/cut problems. These are noise and muffling proxies. Round-two replacements used for Duke 556 and Kozlov KZ-59.','','Source | Hz | End dB | Decision','---|---|---|---']+[a for a,b,c,d in results]+['','## Strongest separation']+ranking(rank[:-6:-1])+['','## Weakest separation']+ranking(rank[:3])+['','## Dropped renders']+(drops or ['None'])+['','## Measurements','','Source | Part | Frames / ms | Peak | True peak | LUFS | Hz | Absolute mean | D95 ms | Python chain','---|---|---|---|---|---|---|---|---|---']+[r[4] for r in rows]+['','## Pair checks',f'{len(pairs)} shipped pairs, ascending margin. Require 120 Hz or 5 percentage points total variation (half summed absolute band differences). Require both within suppressor, oilcan and flashhider. Welch power bands split at 250, 700, 1500, 2500, 4500 and 7000 Hz. Thresholds are engineering choices, not perceptual guarantees.','','Source | A | B | Hz gap | TV pp | Margin','---|---|---|---|---|---']+[f'{n} | {a} | {b} | {h:.2f} | {v:.2f} | {q:.3f}' for q,n,a,b,h,v in pairs]
(out/'REPORT.md').write_text('\n'.join(report),encoding='utf8')
