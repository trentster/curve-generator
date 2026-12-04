import sys,json,random; sys.argv=["x"]; __file__="/home/claude/curve-generator/tests/cli_test.py"
exec(open(__file__).read().split('if __name__ == "__main__":')[0])
rng=random.Random(int(__import__("os").environ.get("SEED","7")))
fails=[]
N=int(__import__('os').environ.get("N","30"))
for i in range(N):
    p={"pattern":rng.choice(["raindrops","waves","sand"]),"size":round(rng.uniform(4,40),1),"depth":round(rng.uniform(0.3,8),2),
       "variation":rng.choice([0,15,30,60,100]),"seed":rng.randint(0,999),"mode":rng.choice(["cut","raise"]),
       "detail":rng.choice(["draft","normal","fine"]),"border_fade":rng.choice([0,0,5,15]),
       "drops":rng.randint(1,12),"ring_spread":rng.choice([20,40,80]),"direction":rng.randint(0,180),"choppiness":rng.choice([0,30,70,100]),
       "swell":rng.choice([0,30,100]),"wind_direction":rng.randint(0,360),"steepness":rng.choice([0,60,100]),"branching":rng.choice([0,30,100]),
       "panel_width":rng.choice([60,100,150]),"panel_length":rng.choice([60,100,150]),"panel_thickness":12}
    res,err=run([plug(p),{"command":"inspect.measure","params":{}}])
    if err and ("too steep" in err or "must be between" in err):
        print("refused (by design)", i, flush=True); continue
    if err:
        fails.append((p,err.split("failed:")[-1][:120])); print("FAIL",i,json.dumps(p),err.split("failed:")[-1][:100],flush=True)
    else:
        print("ok",i,p["pattern"],p["mode"],p["detail"],"d",p["depth"],"s",p["size"],flush=True)
print("FAILS",len(fails),"of",N)
json.dump(fails,open("/tmp/fails.json","w"))
