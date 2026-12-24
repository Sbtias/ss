use std::{collections::HashMap, env, fs, io::{self, Write}, process};

#[derive(Debug, Clone, PartialEq)]
enum TokenKind { Number(f64), String(String), Ident(String), Plus, Minus, Star, Slash, Percent, Eq, EqEq, BangEq, Lt, Gt, LtEq, GtEq, LParen, RParen, Dot, Comma, Semi, Bang, Eof }
#[derive(Debug, Clone)]
struct Token { kind: TokenKind, line: usize, col: usize }
#[derive(Debug)]
struct LangError { message: String, line: usize, col: usize }
impl LangError { fn new(message: impl Into<String>, t: &Token) -> Self { Self { message: message.into(), line: t.line, col: t.col } } }
type Result<T> = std::result::Result<T, LangError>;

fn lex(src: &str) -> Result<Vec<Token>> {
    let chars: Vec<char> = src.chars().collect(); let (mut i, mut line, mut col) = (0,1,1); let mut out=Vec::new();
    while i < chars.len() {
        let c=chars[i]; let (l,cl)=(line,col);
        if c=='\n' { line+=1; col=1; i+=1; continue; }
        if c.is_whitespace() { col+=1; i+=1; continue; }
        if c=='/' && i+1<chars.len() && chars[i+1]=='/' { while i<chars.len() && chars[i]!='\n' {i+=1;col+=1;} continue; }
        let kind = if c.is_ascii_digit() {
            let start=i; while i<chars.len() && (chars[i].is_ascii_digit() || chars[i]=='.') {i+=1;col+=1;}
            let n: String=chars[start..i].iter().collect(); TokenKind::Number(n.parse().map_err(|_|LangError{message:"Invalid number".into(),line:l,col:cl})?)
        } else if c=='"' || c=='\'' {
            let quote=c; i+=1; col+=1; let mut s=String::new();
            while i<chars.len() && chars[i]!=quote {
                if chars[i]=='\\' && i+1<chars.len() { i+=1; col+=1; s.push(match chars[i] {'n'=>'\n','t'=>'\t',x=>x}); }
                else { if chars[i]=='\n' { return Err(LangError{message:"Unclosed string".into(),line:l,col:cl}); } s.push(chars[i]); }
                i+=1; col+=1;
            }
            if i>=chars.len() {return Err(LangError{message:"Unclosed string".into(),line:l,col:cl});}
            i+=1; col+=1; TokenKind::String(s)
        } else if c.is_alphabetic() || c=='_' {
            let start=i; while i<chars.len() && (chars[i].is_alphanumeric() || chars[i]=='_') {i+=1;col+=1;}
            TokenKind::Ident(chars[start..i].iter().collect())
        } else {
            i+=1; col+=1;
            match c {
                '+'=>TokenKind::Plus, '-'=>TokenKind::Minus, '*'=>TokenKind::Star, '/'=>TokenKind::Slash, '%'=>TokenKind::Percent,
                '('=>TokenKind::LParen, ')'=>TokenKind::RParen, '.'=>TokenKind::Dot, ','=>TokenKind::Comma, ';'=>TokenKind::Semi,
                '!'=>if i<chars.len()&&chars[i]=='=' {i+=1;col+=1;TokenKind::BangEq}else{TokenKind::Bang},
                '='=>if i<chars.len()&&chars[i]=='=' {i+=1;col+=1;TokenKind::EqEq}else{TokenKind::Eq},
                '<'=>if i<chars.len()&&chars[i]=='=' {i+=1;col+=1;TokenKind::LtEq}else{TokenKind::Lt},
                '>'=>if i<chars.len()&&chars[i]=='=' {i+=1;col+=1;TokenKind::GtEq}else{TokenKind::Gt},
                _=>return Err(LangError{message:format!("Unexpected character '{c}'"),line:l,col:cl})
            }
        };
        out.push(Token{kind,line:l,col:cl});
    }
    out.push(Token{kind:TokenKind::Eof,line,col}); Ok(out)
}
#[derive(Debug,Clone)] enum Value { Number(f64), String(String), Bool(bool), Nil }
impl Value { fn display(&self)->String {match self {Value::Number(n)=>if n.fract()==0.0 {format!("{}",*n as i64)}else{n.to_string()},Value::String(s)=>s.clone(),Value::Bool(b)=>b.to_string(),Value::Nil=>"nil".into()}} }
struct Engine { tokens:Vec<Token>, pos:usize, vars:HashMap<String,Value>, output:String }
impl Engine {
 fn new(src:&str)->Result<Self>{Ok(Self{tokens:lex(src)?,pos:0,vars:HashMap::new(),output:String::new()})}
 fn token(&self)->&Token{&self.tokens[self.pos]}
 fn advance(&mut self)->Token{let t=self.tokens[self.pos].clone();if !matches!(t.kind,TokenKind::Eof){self.pos+=1;}t}
 fn error<T>(&self,msg:&str)->Result<T>{Err(LangError::new(msg,self.token()))}
 fn eat(&mut self,k:&TokenKind)->bool{if std::mem::discriminant(&self.token().kind)==std::mem::discriminant(k){self.advance();true}else{false}}
 fn semi(&mut self)->Result<()>{if self.eat(&TokenKind::Semi){Ok(())}else{self.error("Expected ';' at end of statement")}}
 fn run(&mut self)->Result<()> {
   while !matches!(&self.token().kind,TokenKind::Eof) {
    if let TokenKind::Ident(ref s)=self.token().kind {
      if s=="use" {self.advance(); if matches!(self.advance().kind,TokenKind::String(_)){self.semi()?;continue}else{return self.error("Expected module name string");}}
      if s=="let" {self.advance(); let name=match self.advance().kind{TokenKind::Ident(n) if !["int8","int16","int32","int64","float32","float64","double","string","bool"].contains(&n.as_str())=>n,TokenKind::Ident(_)=>match self.advance().kind{TokenKind::Ident(n)=>n,_=>return self.error("Expected variable name")},_=>return self.error("Expected variable name")}; if !self.eat(&TokenKind::Eq){return self.error("Expected '=' in declaration");} let v=self.expr()?;self.semi()?;self.vars.insert(name,v);continue;}
      if s=="console" {self.advance();if !self.eat(&TokenKind::Dot){return self.error("Expected '.' after console");} let method=match self.advance().kind{TokenKind::Ident(n)=>n,_=>return self.error("Expected console method")};if method!="print"&&method!="println"{return self.error("Only console.print and console.println are supported by the native preview runtime");}if !self.eat(&TokenKind::LParen){return self.error("Expected '('");}let mut values=Vec::new();if !self.eat(&TokenKind::RParen){loop{values.push(self.expr()?);if self.eat(&TokenKind::RParen){break;}if !self.eat(&TokenKind::Comma){return self.error("Expected ',' or ')'");}}}self.semi()?;let line=values.iter().map(Value::display).collect::<Vec<_>>().join(" ");self.output.push_str(&line);if method=="println"{self.output.push('\n');}continue;}
    }
    let _=self.expr()?;self.semi()?;
   } Ok(())
 }
 fn expr(&mut self)->Result<Value>{self.compare()}
 fn compare(&mut self)->Result<Value>{let mut v=self.term()?;loop{let op=self.token().kind.clone();if !matches!(&op,TokenKind::EqEq|TokenKind::BangEq|TokenKind::Lt|TokenKind::Gt|TokenKind::LtEq|TokenKind::GtEq){break;}self.advance();let r=self.term()?;let (a,b)=match (&v,&r){(Value::Number(a),Value::Number(b))=>(*a,*b),_=>return self.error("Comparison requires numbers")};v=Value::Bool(match op{TokenKind::EqEq=>a==b,TokenKind::BangEq=>a!=b,TokenKind::Lt=>a<b,TokenKind::Gt=>a>b,TokenKind::LtEq=>a<=b,_=>a>=b});}Ok(v)}
 fn term(&mut self)->Result<Value>{let mut v=self.factor()?;loop{let op=self.token().kind.clone();if !matches!(&op,TokenKind::Plus|TokenKind::Minus){break;}self.advance();let r=self.factor()?;v=match (op,v,r){(TokenKind::Plus,Value::Number(a),Value::Number(b))=>Value::Number(a+b),(TokenKind::Minus,Value::Number(a),Value::Number(b))=>Value::Number(a-b),(TokenKind::Plus,Value::String(a),b)=>Value::String(a+&b.display()),(TokenKind::Plus,a,Value::String(b))=>Value::String(a.display()+&b),_=>return self.error("Invalid operands")};}Ok(v)}
 fn factor(&mut self)->Result<Value>{let mut v=self.unary()?;loop{let op=self.token().kind.clone();if !matches!(&op,TokenKind::Star|TokenKind::Slash|TokenKind::Percent){break;}self.advance();let r=self.unary()?;let(a,b)=match(v,r){(Value::Number(a),Value::Number(b))=>(a,b),_=>return self.error("Arithmetic requires numbers")};if b==0.0&&(matches!(&op,TokenKind::Slash|TokenKind::Percent)){return self.error("Division by zero");}v=Value::Number(match op{TokenKind::Star=>a*b,TokenKind::Slash=>a/b,_=>a%b});}Ok(v)}
 fn unary(&mut self)->Result<Value>{if self.eat(&TokenKind::Minus){return match self.unary()?{Value::Number(n)=>Ok(Value::Number(-n)),_=>self.error("Unary '-' requires a number")};}if self.eat(&TokenKind::Bang){return Ok(Value::Bool(!matches!(self.unary()?,Value::Bool(true))));}self.primary()}
 fn primary(&mut self)->Result<Value>{let t=self.advance();match t.kind{TokenKind::Number(n)=>Ok(Value::Number(n)),TokenKind::String(s)=>Ok(Value::String(s)),TokenKind::Ident(n) if n=="true"=>Ok(Value::Bool(true)),TokenKind::Ident(n) if n=="false"=>Ok(Value::Bool(false)),TokenKind::Ident(n)=>self.vars.get(&n).cloned().ok_or_else(||LangError::new(format!("Undefined variable '{n}'"),&t)),TokenKind::LParen=>{let v=self.expr()?;if !self.eat(&TokenKind::RParen){return self.error("Expected ')'");}Ok(v)},_=>Err(LangError::new("Expected expression",&t))}}
}
fn main(){
 let args:Vec<String>=env::args().collect();
 if args.len()<2 {eprintln!("SoftynScript native 3.0.0\nUsage: ss <run|check|version> <file.ss>");process::exit(2);}
 if args[1]=="version"{println!("SoftynScript native 3.0.0 (Rust)");return;}
 if args.len()<3 {eprintln!("Expected a source file.");process::exit(2);}
 let source=match fs::read_to_string(&args[2]){Ok(s)=>s,Err(e)=>{eprintln!("Cannot read {}: {e}",args[2]);process::exit(1)}};
 let mut engine=match Engine::new(&source){Ok(e)=>e,Err(e)=>{eprintln!("{}:{}: {}",e.line,e.col,e.message);process::exit(1)}};
 match engine.run(){Ok(())=>if args[1]=="run"{print!("{}",engine.output);let _=io::stdout().flush();}else if args[1]=="check"{println!("Syntax OK (native Rust parser)");}else{eprintln!("Unknown command: {}",args[1]);process::exit(2)},Err(e)=>{eprintln!("{}:{}: {}",e.line,e.col,e.message);process::exit(1)}}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn evaluates_typed_variables_and_arithmetic() {
        let mut engine = Engine::new("let int32 count = 2 + 3; console.println(count);").unwrap();
        engine.run().unwrap();
        assert_eq!(engine.output, "5\n");
    }
    #[test]
    fn rejects_missing_semicolon() {
        let mut engine = Engine::new("let value = 42").unwrap();
        assert!(engine.run().is_err());
    }
    #[test]
    fn concatenates_strings_and_values() {
        let mut engine = Engine::new("let string name = \"Softyn\"; console.println(\"Hello \" + name);").unwrap();
        engine.run().unwrap();
        assert_eq!(engine.output, "Hello Softyn\n");
    }
}
