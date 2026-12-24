from __future__ import annotations
import ast, json, math, re, sys
from pathlib import Path

TOKEN = re.compile(r'\s+|//[^\n]*|/\*[\s\S]*?\*/|"(?:\\.|[^"\\])*"|\'(?:(?:\\.)|[^\'\\])*\'|\d+(?:\.\d+)?|[A-Za-z_][A-Za-z0-9_]*|->|==|!=|<=|>=|&&|\|\||[{}(),;.+*/%<>=!:-]')
TYPES = {"int8","int16","int32","int64","float32","float64","double","string","bool"}

class SBTError(Exception): pass

def lex(source):
    out=[]
    for m in TOKEN.finditer(source):
        s=m.group()
        if s.isspace() or s.startswith("//") or s.startswith("/*"): continue
        if s[0] in ('"', "'"): out.append(("STRING", ast.literal_eval(s)))
        elif s[0].isdigit(): out.append(("NUMBER", float(s) if "." in s else int(s)))
        elif s[0].isalpha() or s[0]=="_": out.append(("NAME",s))
        else: out.append((s,s))
    out.append(("EOF",None)); return out

class Parser:
    def __init__(self, source): self.t=lex(source); self.i=0
    def peek(self): return self.t[self.i]
    def take(self, kind=None):
        t=self.peek()
        if kind and t[0]!=kind: raise SBTError(f"Expected {kind}, got {t[0]} ({t[1]})")
        self.i+=1; return t
    def match(self,*k):
        if self.peek()[0] in k: return self.take()
        return None
    def name(self): return self.take("NAME")[1]
    def parse(self):
        body=[]
        while self.peek()[0]!="EOF": body.append(self.statement())
        return ("program",body)
    def block(self):
        self.take("{"); b=[]
        while self.peek()[0]!="}":
            if self.peek()[0]=="EOF": raise SBTError("Unclosed block")
            b.append(self.statement())
        self.take("}"); return ("block",b)
    def statement(self):
        if self.peek()==("NAME","use"):
            self.take(); module=self.take("STRING")[1]; self.take(";")
            return ("use",module)
        if self.peek()==("NAME","let"):
            self.take(); first=self.name(); typ=None
            if first in TYPES:
                typ=first; n=self.name()
            else:
                n=first
                if self.match(":"): typ=self.name()
                elif self.peek()[0]=="NAME":
                    second=self.take()[1]
                    if second in TYPES: typ=second
                    else: typ=first; n=second
            target=("var",n)
            while self.match("."):
                target=("get",target,self.name())
            self.take("="); e=self.expr(); self.take(";")
            return ("let_property",target,e) if target[0]=="get" else ("let",n,typ,e)
        visibility="private"
        if self.peek()==("NAME","pv"):
            self.take(); visibility="private"
        elif self.peek()==("NAME","pb"):
            self.take(); visibility="public"
        if self.peek()==("NAME","fn"):
            self.take(); n=self.name(); self.take("("); params=[]
            if self.peek()[0]!=")":
                while True:
                    first=self.name(); typ=None
                    if first in TYPES:
                        typ=first; p=self.name()
                    else:
                        p=first
                        if self.peek()[0]=="NAME" and self.peek()[1] in TYPES: typ=self.take()[1]
                    params.append((p,typ))
                    if not self.match(","): break
            self.take(")"); ret=None
            if self.match("->"): ret=self.name()
            return ("fn",n,params,ret,self.block(),visibility)
        if self.peek()==("NAME","enum"):
            self.take(); n=self.name(); self.take("{"); members=[]
            while self.peek()[0]!="}":
                member=self.name()
                value=None
                if self.match(":"):
                    value=self.expr()
                    if value[0] not in ("lit",):
                        raise SBTError("Enum values must be literal strings, numbers, or booleans")
                    value=value[1]
                else:
                    value=member
                members.append((member,value))
                if not self.match(",") and self.peek()[0]!="}": raise SBTError("Expected ',' or '}' in enum")
            self.take("}"); return ("enum",n,members)
        if self.peek()==("NAME","class"):
            self.take(); n=self.name(); self.take("{"); members=[]
            while self.peek()[0]!="}":
                if self.peek()[0]=="EOF": raise SBTError("Unclosed class")
                member=self.statement()
                if member[0] not in ("let","fn"): raise SBTError("Classes can contain fields and methods")
                members.append(member)
            self.take("}"); return ("class",n,members)
        if self.peek()==("NAME","if"):
            self.take(); cond=self.expr(); yes=self.block(); no=None
            if self.peek()==("NAME","else"): self.take(); no=self.block()
            return ("if",cond,yes,no)
        if self.peek()==("NAME","while"):
            self.take(); cond=self.expr(); return ("while",cond,self.block())
        if self.peek()==("NAME","return"):
            self.take(); e=None if self.peek()[0] in (";","}") else self.expr(); self.take(";"); return ("return",e)
        if self.peek()[0]=="{": return self.block()
        e=self.expr(); self.take(";"); return ("expr",e)
    PRE={ "=":1,"||":2,"&&":3,"==":4,"!=":4,"<":5,">":5,"<=":5,">=":5,"+":6,"-":6,"*":7,"/":7,"%":7}
    def expr(self,minp=0):
        t=self.take()
        if t[0]=="NUMBER" or t[0]=="STRING": left=("lit",t[1])
        elif t[0]=="NAME" and t[1] in ("true","false"): left=("lit",t[1]=="true")
        elif t[0]=="NAME": left=("var",t[1])
        elif t[0] in ("-","!"): left=("unary",t[0],self.expr(8))
        elif t[0]=="(": left=self.expr(); self.take(")")
        elif t[0]=="{":
            pairs=[]
            if self.peek()[0]!="}":
                while True:
                    key=self.take()
                    if key[0] not in ("STRING","NUMBER","NAME"): raise SBTError("Invalid dictionary key")
                    self.take(":")
                    pairs.append((key[1],self.expr()))
                    if not self.match(","): break
            self.take("}")
            left=("dict",pairs)
        else: raise SBTError(f"Unexpected token {t[0]} ({t[1]})")
        while True:
            if self.peek()[0]=="(":
                self.take(); args=[]
                if self.peek()[0]!=")":
                    while True:
                        args.append(self.expr())
                        if not self.match(","): break
                self.take(")"); left=("call",left,args); continue
            if self.peek()[0]==".":
                self.take(); left=("get",left,self.name()); continue
            op=self.peek()[0]; p=self.PRE.get(op,-1)
            if p<minp: break
            self.take()
            right=self.expr(p if op=="=" else p+1)
            left=("assign",left,right) if op=="=" else ("binary",op,left,right)
        return left

class Env:
    def __init__(self,parent=None): self.parent=parent; self.values={}
    def get(self,n):
        if n in self.values: return self.values[n]
        if self.parent: return self.parent.get(n)
        raise SBTError(f"Undefined name: {n}")
    def set(self,n,v):
        if n in self.values: self.values[n]=v
        elif self.parent and self.parent.has(n): self.parent.set(n,v)
        else: self.values[n]=v
    def has(self,n): return n in self.values or bool(self.parent and self.parent.has(n))

class SBTDictionary:
    def __init__(self, initial=None): self.data=dict(initial or {})
    def get(self,key,default=None): return self.data.get(key,default)
    def set(self,key,value): self.data[key]=value; return value
    def remove(self,key): return self.data.pop(key,None)
    def has(self,key): return key in self.data
    def keys(self): return list(self.data.keys())
    def values(self): return list(self.data.values())
    def size(self): return len(self.data)
    def __repr__(self): return repr(self.data)

def create_app_namespace():
    def new():
        try: import tkinter as tk
        except Exception as exc: raise SBTError("Desktop apps require Tkinter: "+str(exc))
        root=tk.Tk(); root.title("SoftynScript App"); root.geometry("800x600")
        def title(value): root.title(str(value)); return value
        def size(width,height): root.geometry(f"{int(width)}x{int(height)}")
        def label(value): w=tk.Label(root,text=str(value)); w.pack(padx=10,pady=8); return w
        def button(value,callback=None):
            w=tk.Button(root,text=str(value),command=(lambda:callback()) if callable(callback) else None); w.pack(padx=10,pady=5); return w
        return {"title":title,"size":size,"label":label,"button":button,"run":root.mainloop}
    return {"new":new}

def create_game_namespace():
    def new():
        try: import tkinter as tk
        except Exception as exc: raise SBTError("Game windows require Tkinter: "+str(exc))
        root=tk.Tk(); root.title("SoftynScript Game"); root.geometry("800x600")
        canvas=tk.Canvas(root,width=800,height=600,bg="#202020",highlightthickness=0); canvas.pack(fill="both",expand=True)
        def size(w,h): root.geometry(f"{int(w)}x{int(h)}"); canvas.config(width=int(w),height=int(h))
        def background(color): canvas.config(bg=str(color))
        def rect(x,y,w,h,color): return canvas.create_rectangle(x,y,x+w,y+h,fill=color,outline="")
        def circle(x,y,r,color): return canvas.create_oval(x-r,y-r,x+r,y+r,fill=color,outline="")
        def text_draw(x,y,value,color="white",size=20): return canvas.create_text(x,y,text=str(value),fill=color,font=("Arial",int(size)))
        return {"size":size,"background":background,"rect":rect,"circle":circle,"text":text_draw,"run":root.mainloop}
    return {"new":new}

class ReturnSignal(Exception):
    def __init__(self,value): self.value=value

class Function:
    def __init__(self,params,body,closure,ret_type=None,visibility="private"):
        self.params=params; self.body=body; self.closure=closure; self.ret_type=ret_type; self.visibility=visibility

def create_langkit_namespace():
    """Build JSON specifications for small programming languages."""
    state = {"name": "NewLanguage", "extension": ".lang", "keywords": [],
             "types": [], "operators": [], "rules": []}

    def create(name, extension=".lang"):
        if not isinstance(name, str) or not isinstance(extension, str):
            raise SBTError("langkit.create expects strings")
        state.update({"name": name, "extension": extension, "keywords": [],
                      "types": [], "operators": [], "rules": []})
        return name

    def add_unique(key, value):
        if not isinstance(value, str) or not value:
            raise SBTError("Language elements must be non-empty strings")
        if value not in state[key]:
            state[key].append(value)
        return value

    def add_rule(name, pattern):
        if not isinstance(name, str) or not isinstance(pattern, str):
            raise SBTError("langkit.rule expects a name and regex pattern")
        re.compile(pattern)
        state["rules"].append({"name": name, "pattern": pattern})
        return name

    def build():
        return json.dumps({"format": "SBT-LANGUAGE-SPEC", "name": state["name"],
                           "extension": state["extension"], "keywords": state["keywords"],
                           "types": state["types"], "operators": state["operators"],
                           "rules": state["rules"]}, ensure_ascii=False, indent=2)

    def tokenize(source):
        if not isinstance(source, str):
            raise SBTError("langkit.tokenize expects a string")
        tokens = []
        position = 0
        operators = sorted(state["operators"], key=len, reverse=True)
        while position < len(source):
            if source[position].isspace():
                position += 1
                continue
            operator = next((op for op in operators if source.startswith(op, position)), None)
            if operator is not None:
                tokens.append({"type": "OPERATOR", "value": operator})
                position += len(operator)
                continue
            matched = False
            for rule in state["rules"]:
                match = re.match(rule["pattern"], source[position:])
                if match and match.end() > 0:
                    value = match.group(0)
                    kind = "KEYWORD" if rule["name"] == "identifier" and value in state["keywords"] else rule["name"]
                    tokens.append({"type": kind, "value": value})
                    position += len(value)
                    matched = True
                    break
            if not matched:
                raise SBTError(f"langkit tokenizer: no rule matches at position {position}")
        return json.dumps(tokens, ensure_ascii=False)

    def save(filename):
        target = Path(filename)
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(build(), encoding="utf-8")
        return str(target)

    return {"create": create,
            "keyword": lambda value: add_unique("keywords", value),
            "type": lambda value: add_unique("types", value),
            "operator": lambda value: add_unique("operators", value),
            "rule": add_rule, "tokenize": tokenize, "build": build, "save": save}


def console_input(prompt=""):
    """Read one line of text from standard input."""
    if not isinstance(prompt, str):
        raise SBTError("console.input expects a string prompt")
    return input(prompt)


class RuntimeEnumMember:
    def __init__(self, enum_name, member, value):
        self.enum_name=enum_name; self.member=member; self.value=value
    def __str__(self):
        return str(self.value)
    def __repr__(self):
        return str(self.value)
    def __eq__(self, other):
        if isinstance(other, RuntimeEnumMember):
            return self.enum_name == other.enum_name and self.member == other.member
        return self.value == other

class RuntimeClass:
    def __init__(self, name, fields, methods, closure):
        self.name=name; self.fields=fields; self.methods=methods; self.closure=closure

class RuntimeInstance:
    def __init__(self, definition):
        self.definition=definition; self.fields={}

class BoundMethod:
    def __init__(self, instance, function):
        self.instance=instance; self.function=function

class Interpreter:
    def __init__(self):
        self.global_env=Env()
        self.global_env.values.update({
            "langkit": create_langkit_namespace(),
            "console": {
                "to_app": create_app_namespace(),
                "to_game": create_game_namespace(),
                "println": lambda *x: print(*x),
                "print": lambda *x: print(*x, end=""),
                "input": console_input
            },
            "print": lambda *x: print(*x),
            "math": {"sqrt":math.sqrt,"pow":pow,"floor":math.floor,"ceil":math.ceil,"abs":abs,"pi":math.pi},
            "len":len,"str":str,"int":int,"float":float
        })
    def eval_expr(self,node,env):
        k=node[0]
        if k=="lit": return node[1]
        if k=="dict": return SBTDictionary({key:self.eval_expr(value,env) for key,value in node[1]})
        if k=="var": return env.get(node[1])
        if k=="get":
            obj=self.eval_expr(node[1],env); key=node[2]
            if isinstance(obj,dict) and key in obj: return obj[key]
            if isinstance(obj,str) and key=="startswith":
                return lambda prefix: obj.startswith(prefix)
            if isinstance(obj,SBTDictionary):
                methods={"get":obj.get,"set":obj.set,"remove":obj.remove,"has":obj.has,"keys":obj.keys,"values":obj.values,"size":obj.size}
                if key in methods: return methods[key]
                if key in obj.data: return obj.data[key]
            if isinstance(obj,RuntimeInstance):
                if key in obj.fields: return obj.fields[key]
                if key in obj.definition.methods: return BoundMethod(obj,obj.definition.methods[key])
            raise SBTError(f"Unknown property: {key}")
        if k=="unary":
            v=self.eval_expr(node[2],env); return -v if node[1]=="-" else not v
        if k=="assign":
            target=node[1]
            v=self.eval_expr(node[2],env)
            if target[0]=="var": env.set(target[1],v); return v
            if target[0]=="get":
                obj=self.eval_expr(target[1],env)
                if isinstance(obj,RuntimeInstance): obj.fields[target[2]]=v; return v
                if isinstance(obj,dict): obj[target[2]]=v; return v
                if isinstance(obj,SBTDictionary): obj.data[target[2]]=v; return v
            raise SBTError("Assignment target must be a variable or object property")
        if k=="binary":
            op=node[1]; a=self.eval_expr(node[2],env)
            if op=="&&": return bool(a) and bool(self.eval_expr(node[3],env))
            if op=="||": return bool(a) or bool(self.eval_expr(node[3],env))
            b=self.eval_expr(node[3],env)
            return {"+":lambda:a+b,"-":lambda:a-b,"*":lambda:a*b,"/":lambda:a/b,"%":lambda:a%b,
             "==":lambda:a==b,"!=":lambda:a!=b,"<":lambda:a<b,">":lambda:a>b,"<=":lambda:a<=b,">=":lambda:a>=b}[op]()
        if k=="call":
            fn=self.eval_expr(node[1],env); args=[self.eval_expr(x,env) for x in node[2]]
            if isinstance(fn,RuntimeClass):
                instance=RuntimeInstance(fn)
                for field in fn.fields:
                    _,name,typ,expr=field
                    value=self.eval_expr(expr,fn.closure)
                    if typ: self.check_type(value,typ)
                    instance.fields[name]=value
                return instance
            if isinstance(fn,BoundMethod):
                method=fn.function
                if len(args)!=len(method.params): raise SBTError("Wrong number of method arguments")
                local=Env(method.closure); local.values["this"]=fn.instance
                for (name,_),value in zip(method.params,args): local.values[name]=value
                try: self.exec_block(method.body,local)
                except ReturnSignal as r: return r.value
                return None
            if isinstance(fn,Function):
                if len(args)!=len(fn.params): raise SBTError("Wrong number of function arguments")
                local=Env(fn.closure)
                for (name,_),value in zip(fn.params,args): local.values[name]=value
                try: self.exec_block(fn.body,local)
                except ReturnSignal as r:
                    result=r.value
                    if fn.ret_type and fn.ret_type!="void": self.check_type(result,fn.ret_type)
                    elif fn.ret_type=="void" and result is not None: raise SBTError("void function cannot return a value")
                    return result
                if fn.ret_type and fn.ret_type!="void": raise SBTError(f"Function must return {fn.ret_type}")
                return None
            if callable(fn): return fn(*args)
            raise SBTError("Value is not callable")
        raise SBTError(f"Invalid expression node: {k}")
    def exec_stmt(self,s,env):
        k=s[0]
        if k=="program" or k=="block": self.exec_block(s[1],env)
        elif k=="use": pass
        elif k=="let":
            v=self.eval_expr(s[3],env); typ=s[2]
            if typ and isinstance(v,str) and typ in ("int8","int16","int32","int64"):
                try: v=int(v.strip())
                except ValueError: raise SBTError(f"Input value {v!r} is not a valid {typ}")
            elif typ and isinstance(v,str) and typ in ("float32","float64","double"):
                try: v=float(v.strip())
                except ValueError: raise SBTError(f"Input value {v!r} is not a valid {typ}")
            if typ: self.check_type(v,typ)
            env.values[s[1]]=v
        elif k=="let_property":
            target=s[1]
            value=self.eval_expr(s[2],env)
            if target[0]!="get": raise SBTError("Property declaration requires an object property")
            obj=self.eval_expr(target[1],env)
            key=target[2]
            if isinstance(obj,SBTDictionary): obj.data[key]=value
            elif isinstance(obj,dict): obj[key]=value
            elif isinstance(obj,RuntimeInstance): obj.fields[key]=value
            else: raise SBTError("Property assignment target must be a table or object")
        elif k=="fn": env.values[s[1]]=Function(s[2],s[4][1],env,s[3],s[5])
        elif k=="enum": env.values[s[1]]={member:RuntimeEnumMember(s[1],member,value) for member,value in s[2]}
        elif k=="class":
            fields=[m for m in s[2] if m[0]=="let"]
            methods={m[1]:Function(m[2],m[4][1],env,m[3],m[5]) for m in s[2] if m[0]=="fn"}
            env.values[s[1]]=RuntimeClass(s[1],fields,methods,env)
        elif k=="expr": self.eval_expr(s[1],env)
        elif k=="if":
            if self.eval_expr(s[1],env): self.exec_block(s[2][1],Env(env))
            elif s[3]: self.exec_block(s[3][1],Env(env))
        elif k=="while":
            count=0
            while self.eval_expr(s[1],env):
                self.exec_block(s[2][1],Env(env)); count+=1
                if count>1000000: raise SBTError("Loop limit reached")
        elif k=="return": raise ReturnSignal(self.eval_expr(s[1],env) if s[1] else None)
    def exec_block(self,body,env):
        for s in body: self.exec_stmt(s,env)
    def check_type(self,v,t):
        ok={"string":lambda:isinstance(v,str),"bool":lambda:isinstance(v,bool),
        "int8":lambda:isinstance(v,int) and not isinstance(v,bool) and -128<=v<=127,
        "int16":lambda:isinstance(v,int) and not isinstance(v,bool) and -32768<=v<=32767,
        "int32":lambda:isinstance(v,int) and not isinstance(v,bool) and -(2**31)<=v<2**31,
        "int64":lambda:isinstance(v,int) and not isinstance(v,bool) and -(2**63)<=v<2**63,
        "float32":lambda:isinstance(v,(int,float)) and not isinstance(v,bool),
        "float64":lambda:isinstance(v,(int,float)) and not isinstance(v,bool),
        "double":lambda:isinstance(v,(int,float)) and not isinstance(v,bool),
        "dict":lambda:isinstance(v,SBTDictionary)}
        if t not in ok:
            if isinstance(v,RuntimeInstance) and v.definition.name==t: return
            if isinstance(v,RuntimeEnumMember) and v.enum_name==t: return
            raise SBTError(f"Unknown type: {t}")
        if not ok[t](): raise SBTError(f"Value {v!r} does not match type {t}")
    def run(self,tree):
        self.exec_stmt(tree,self.global_env)

def load_source(path, seen=None):
    path=Path(path).resolve(); seen=seen or set()
    if path in seen: return ""
    seen.add(path)
    if not path.exists(): raise SBTError(f"File not found: {path}")
    src=path.read_text(encoding="utf-8"); pieces=[]
    for line_number,line in enumerate(src.splitlines(),1):
        stripped=line.strip()
        if stripped.startswith("use "):
            m=re.fullmatch(r'use\s+["\']([^"\']+)["\']\s*;',stripped)
            if not m:
                raise SBTError(f"Invalid import on line {line_number}. Use: use 'module';")
            lib=m.group(1)
            if lib in ("math", "langkit"): continue
            candidates=[path.parent/"libs"/(lib+".ss"),Path.cwd()/"libs"/(lib+".ss")]
            found=next((p for p in candidates if p.exists()),None)
            if not found: raise SBTError(f"Library '{lib}' not found. Add libs/{lib}.ss")
            pieces.append(load_source(found,seen))
        elif stripped.startswith("--include"):
            raise SBTError(f"Old --include syntax is no longer supported (line {line_number}). Use: use 'module';")
        else: pieces.append(line)
    return "\n".join(pieces)

def compile_source(source):
    tree=Parser(source).parse()
    return {"format":"SBTBC","version":1,"program":tree}

def run_source(path):
    source=load_source(path); tree=Parser(source).parse(); Interpreter().run(tree)

def run_bytecode(path):
    data=json.loads(Path(path).read_text(encoding="utf-8"))
    if data.get("format")!="SBTBC" or data.get("version")!=1: raise SBTError("Unsupported bytecode format")
    Interpreter().run(data["program"])
