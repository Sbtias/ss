import argparse, json, sys
from pathlib import Path
from .runtime import SBTError, compile_source, load_source, run_source, run_bytecode

def main():
    p=argparse.ArgumentParser(prog="sbt",description="SBT Lang interpreter and compiler")
    sub=p.add_subparsers(dest="command",required=True)
    for cmd in ("run","check"):
        q=sub.add_parser(cmd); q.add_argument("file")
    c=sub.add_parser("compile"); c.add_argument("file"); c.add_argument("-o","--output")
    e=sub.add_parser("exec"); e.add_argument("file")
    a=p.parse_args()
    try:
        if a.command=="run": run_source(a.file)
        elif a.command=="check":
            compile_source(load_source(a.file)); print("Syntax OK")
        elif a.command=="compile":
            data=compile_source(load_source(a.file)); out=Path(a.output or (str(Path(a.file).with_suffix(".sbc"))))
            out.write_text(json.dumps(data,ensure_ascii=False),encoding="utf-8")
            print(f"Compiled: {out}")
        elif a.command=="exec": run_bytecode(a.file)
    except (SBTError, OSError, ValueError, TypeError) as ex:
        print(f"SBT error: {ex}",file=sys.stderr); raise SystemExit(1)

if __name__=="__main__": main()
