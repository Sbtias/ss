import argparse, json, sys
from pathlib import Path
from .runtime import SBTError, compile_source, load_source, run_source, run_bytecode

def main():
    p=argparse.ArgumentParser(prog="ss",description="SoftynScript interpreter and compiler")
    sub=p.add_subparsers(dest="command",required=True)
    for cmd in ("run","check"):
        q=sub.add_parser(cmd); q.add_argument("file")
    c=sub.add_parser("compile"); c.add_argument("file"); c.add_argument("-o","--output")
    e=sub.add_parser("exec"); e.add_argument("file")
    sub.add_parser("ide", help="Open the SoftynScript desktop IDE")
    n=sub.add_parser("new_program", aliases=["new"]); n.add_argument("name"); n.add_argument("-libreria", action="store_true", dest="library")
    a=p.parse_args()
    try:
        if a.command=="ide":
            from .ide import main as ide_main
            ide_main()
        elif a.command=="run": run_source(a.file)
        elif a.command=="check":
            compile_source(load_source(a.file)); print("Syntax OK")
        elif a.command=="compile":
            data=compile_source(load_source(a.file)); out=Path(a.output or (str(Path(a.file).with_suffix(".sbc"))))
            out.write_text(json.dumps(data,ensure_ascii=False),encoding="utf-8")
            print(f"Compiled: {out}")
        elif a.command=="exec": run_bytecode(a.file)
        elif a.command in ("new_program", "new"):
            name=a.name
            if not name.replace("_","").replace("-","").isalnum():
                raise SBTError("Use only letters, numbers, '-' and '_' in the program name")
            if a.library:
                target=Path("libs")/(name+".ss")
                if target.exists(): raise SBTError(f"Library already exists: {target}")
                target.parent.mkdir(parents=True,exist_ok=True)
                target.write_text(f'// {name} library\n\nfn hello() {{\n    console.println("Hello from {name}!");\n}}\n',encoding="utf-8")
            else:
                target=Path(name)/"main.ss"
                if target.exists(): raise SBTError(f"Program already exists: {target}")
                target.parent.mkdir(parents=True,exist_ok=True)
                target.write_text(f'fn main() {{\n    console.println("Hello from {name}!");\n}}\n\nmain();\n',encoding="utf-8")
            print(f"Created: {target}")
    except (SBTError, OSError, ValueError, TypeError) as ex:
        print(f"SoftynScript error: {ex}",file=sys.stderr); raise SystemExit(1)

if __name__=="__main__": main()
