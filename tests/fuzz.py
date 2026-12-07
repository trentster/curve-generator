import sys,json,random; sys.argv=["x"]; __file__=__import__("os").path.join(__import__("os").path.dirname(__import__("os").path.abspath(sys.argv[0] if False else __file__ if False else "tests/fuzz.py")),"cli_test.py")
exec(open(__file__).read().split('if __name__ == "__main__":')[0])
MANIFEST=json.load(open(os.path.join(PKG,"plugin.json")))
rng=random.Random(int(__import__("os").environ.get("SEED","7")))
fails=[]
N=int(__import__('os').environ.get("N","30"))
for i in range(N):
    pats=__import__("os").environ.get("PATTERNS","raindrops,waves,sand,wood,hammered,hills,cells").split(",")
    size=round(rng.uniform(4,40),1)
    p={"pattern":rng.choice(pats),"size":size,"depth":round(rng.uniform(0.05,0.7)*size,2),"hammer_diameter":round(rng.uniform(5,40),1),"size_variation":rng.choice([0,30,100]),
       "variation":rng.choice([0,15,30,60,100]),"seed":rng.randint(0,999),"mode":rng.choice(["cut","raise"]),
       "detail":rng.choice(["draft","normal","fine"]),"border_fade":rng.choice([0,0,5,15]),
       "drops":rng.randint(0,40),"ring_spread":rng.choice([20,40,80]),"direction":rng.randint(0,180),"choppiness":rng.choice([0,30,70,100]),
       "swell":rng.choice([0,30,100]),"wind_direction":rng.randint(0,360),"steepness":rng.choice([0,60,100]),"branching":rng.choice([0,30,100]),
       "grain_direction":rng.randint(0,180),"knots":rng.randint(0,8),"knot_size":rng.choice([6,14,30]),"figure":rng.choice([0,40,100]),"overlap":rng.choice([0,50,100]),"roughness":rng.choice([0,30,100]),"ridges":rng.choice([0,50,100]),"terraces":rng.choice([0,0,4,10]),"cell_style":rng.choice(["paving","pebbles","ridges"]),"groove":rng.choice([1,3,6]),
       "panel_width":rng.choice([60,100,150]),"panel_length":rng.choice([60,100,150]),"panel_thickness":40}
    keys=set(next(e for e in MANIFEST["runtime"]["entries"] if e["name"]==ENTRY[p["pattern"]])["input_schema"]["properties"])
    p={k:v for k,v in p.items() if k in keys or k=="pattern"}
    res,err=run([plug(p),{"command":"inspect.measure","params":{}}])
    if err and ("too steep" in err or "Too steep" in err or "must be between" in err or "must be at most" in err or "must be at least" in err or "steeper than the" in err or "too big for" in err or "too detailed for" in err or "can't be used with" in err or "Tiles need" in err or "too small to" in err or "deeper than the part" in err or "must be more than" in err or "too long for" in err or "too deep for" in err or "too small for" in err or "too long for" in err or "interactive_required" in err):
        print("refused (by design)", i, flush=True); continue
    if err:
        fails.append((p,err.split("failed:")[-1][:120])); print("FAIL",i,json.dumps(p),err.split("failed:")[-1][:100],flush=True)
    else:
        print("ok",i,p["pattern"],p["mode"],p["detail"],"d",p["depth"],"s",p.get("size",p.get("hammer_diameter")),flush=True)
print("FAILS",len(fails),"of",N)
json.dump(fails,open("/tmp/fails.json","w"))
