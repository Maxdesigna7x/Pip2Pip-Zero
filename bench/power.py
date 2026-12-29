"""Sample Intel RAPL package and NVIDIA board energy at the measured boundaries."""
import ctypes as c
import json
import sys
import time
from pathlib import Path
from compare import stats

rapl=Path('/sys/class/powercap/intel-rapl:0')
nv=c.CDLL('libnvidia-ml.so.1')
device=c.c_void_p()

def check(code):
    if code:
        raise RuntimeError(f'NVML error {code}')

def sample():
    gpu=c.c_ulonglong()
    check(nv.nvmlDeviceGetTotalEnergyConsumption(device,c.byref(gpu)))
    return (time.monotonic(),int((rapl/'energy_uj').read_text()),gpu.value)

if __name__=='__main__':
    check(nv.nvmlInit_v2())
    check(nv.nvmlDeviceGetHandleByIndex_v2(0,c.byref(device)))
    wrap=int((rapl/'max_energy_range_uj').read_text())
    pid=int(sys.argv[1])
    c0,m0,_=stats(pid)
    host=int(sys.argv[2]) if len(sys.argv)>2 else None
    if host:
        h0,r0,_=stats(host)
    t0,p0,g0=sample()
    print("ready",flush=True)
    input()
    t1,p1,g1=sample()
    c1,m1,_=stats(pid)
    dt=t1-t0
    extra={}
    if host:
        h1,r1,_=stats(host)
        extra=dict(host_cpu_pct=100*(h1-h0)/dt,host_pss_mib=(r1+r0)/2)
    print(json.dumps(dict(**extra,seconds=dt,cpu_pct=100*(c1-c0)/dt,pss_mib=(m1+m0)/2,
         package_w=((p1-p0)%wrap)/1e6/dt,board_w=(g1-g0)/1e3/dt)),flush=True)
    nv.nvmlShutdown()
