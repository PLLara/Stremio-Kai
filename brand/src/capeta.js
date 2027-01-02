// O Capeta: um balde de pipoca possuído. Um shader gera todas as brasas e caras.
// Usado só para exportar imagens. Não vai ao vivo na página: compilar isto trava a primeira visita.
export const BRASAS = {
  // fogo, núcleo, fundo da brasa, listra do balde
  brasa:    ['#ff5a1a', '#ffe08a', '#8a1003', '#e0222e'],
  alma:     ['#2fc9e6', '#dcffff', '#063e63', '#1387b4'],
  febre:    ['#ff3a93', '#ffd0e2', '#6a043c', '#d61d72'],
  enxofre:  ['#cfe01c', '#fdffc0', '#4f5a02', '#8f9f0a'],
  cobre:    ['#ff9a1f', '#fff0b0', '#8a3a02', '#e08a12'],
  sangue:   ['#ee1530', '#ffa58a', '#560212', '#a80c22'],
  heresia:  ['#9b45ff', '#ecd0ff', '#300878', '#6627c2'],
  peste:    ['#43dc6b', '#deffca', '#06502a', '#178f42'],
};
export const CARAS = { feliz: 0, dormindo: 1, baixando: 2, piscando: 3, rindo: 4, surpresa: 5, nada: 9 };

const FRAG = `#version 300 es
precision highp float;
uniform vec2 res; uniform vec3 fogo, nucleo, fundo, listra; uniform int cara; uniform float seed, zoom, incl, aa, aura, soFogo; uniform vec2 olhar, centro;
out vec4 frag;
float smin(float a,float b,float k){float h=max(k-abs(a-b),0.)/k;return min(a,b)-h*h*k*.25;}
mat2 rot(float a){float c=cos(a),s=sin(a);return mat2(c,-s,s,c);}
float h1(float n){return fract(sin(n*91.7+seed*17.3)*4375.5);}
vec3 h3(vec3 p){p=vec3(dot(p,vec3(127.1,311.7,74.7)),dot(p,vec3(269.5,183.3,246.1)),dot(p,vec3(113.5,271.9,124.6)));return fract(sin(p)*43758.5453);}
float ruido(vec3 p){vec3 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);float r=0.;for(int k=0;k<8;k++){vec3 o=vec3(k&1,(k>>1)&1,(k>>2)&1);vec3 w=mix(1.-f,f,o);r+=w.x*w.y*w.z*h3(i+o).x;}return r;}
float fbm(vec3 p){return ruido(p)*.55+ruido(p*2.1+3.)*.28+ruido(p*4.3+7.)*.17;}
// distância até a borda da célula: vira rachadura
float racha(vec3 p){vec3 i=floor(p),f=fract(p);vec3 mr;float md=9.;vec3 mg;
  for(int x=-1;x<=1;x++)for(int y=-1;y<=1;y++)for(int z=-1;z<=1;z++){vec3 g=vec3(x,y,z),r=g+h3(i+g+seed)-f;float d=dot(r,r);if(d<md){md=d;mr=r;mg=g;}}
  md=9.;for(int x=-2;x<=2;x++)for(int y=-2;y<=2;y++)for(int z=-2;z<=2;z++){vec3 g=mg+vec3(x,y,z),r=g+h3(i+g+seed)-f;if(dot(mr-r,mr-r)>1e-5)md=min(md,dot(.5*(mr+r),normalize(r-mr)));}
  return md;}
float cx(vec3 p,vec3 b,float r){vec3 q=abs(p)-b+r;return length(max(q,0.))+min(max(q.x,max(q.y,q.z)),0.)-r;}
float rq(vec2 p,vec2 b,float r){vec2 q=abs(p)-b+r;return length(max(q,0.))+min(max(q.x,q.y),0.)-r;}
// o balde fica um pouco virado; cada semente vira para um lado
vec3 loc(vec3 p){p.xy=rot(incl)*p.xy;p.yz=rot(.12)*p.yz;p.xz=rot((h1(50.)-.5)*.80*min(seed,1.))*p.xz;return p;}
const vec3 B=vec3(.76,.74,.50);const float CY=-.27;
float abre(float y){return 1.+.17*(y-CY)/B.y;}
vec3 plano(vec3 p){float k=abre(p.y);return vec3(p.x/k,p.y-CY,p.z/k);}
float chifre(vec3 p){ // sai da aba, abre para fora e fecha a ponta para dentro
  p.x=abs(p.x);p-=vec3(.72,.58,.0);float H=.72,t=clamp(p.y/H,0.,1.);
  p.x-=.30*sin(t*3.05);p.z-=.08*t;
  float r=.205*pow(1.-t,.70)+.004;r+=.010*sin(t*44.)*(1.-t)*smoothstep(.02,.12,t);
  return max(length(p.xz)-r,max(-p.y-.10,p.y-H))*.52;}
float estouro(vec3 p,vec3 c,float r,float i){ // uma pipoca branca: quatro pétalas soltas
  p-=c;p.xy=rot(i*2.1)*p.xy;float d=length(p-vec3(0,0,-.1)*r)-r*.70;
  d=smin(d,length(p-vec3(.66,.22,.12)*r)-r*.60,r*.30);d=smin(d,length(p-vec3(-.46,.56,.05)*r)-r*.62,r*.30);
  d=smin(d,length(p-vec3(-.40,-.56,.16)*r)-r*.55,r*.26);return smin(d,length(p-vec3(.38,-.54,.24)*r)-r*.48,r*.24);}
vec2 mapa(vec3 w){
  vec3 p=loc(w),q=plano(p);
  float d=cx(q,B,.025)*.86;
  float aba=cx(p-vec3(0,.52,0),vec3(.95,.085,.65),.03);d=min(d,aba);
  float c=chifre(p);
  float e=cx(p-vec3(.02,.78,.03),vec3(.60,.27,.42),0.);if(e<.12){e=estouro(p,vec3(-.32,.69,.20),.170,1.);e=min(e,estouro(p,vec3(.02,.71,.26),.185,2.));e=min(e,estouro(p,vec3(.35,.69,.18),.170,3.));
  e=min(e,estouro(p,vec3(-.16,.80,-.10),.180,4.));e=min(e,estouro(p,vec3(.20,.81,-.12),.180,5.));}
  if(e<d&&e<c)return vec2(e,2.);
  return c<d?vec2(smin(d,c,.02),1.):vec2(smin(d,c,.02),0.);}
vec3 normal(vec3 p){vec2 e=vec2(.003,0);return normalize(vec3(mapa(p+e.xyy).x-mapa(p-e.xyy).x,mapa(p+e.yxy).x-mapa(p-e.yxy).x,mapa(p+e.yyx).x-mapa(p-e.yyx).x));}
float tri(float x){return abs(fract(x)-.5)*2.;}
float tri3(vec2 p,vec2 a,vec2 b,vec2 c){ // triângulo pelos três lados
  vec2 x=normalize(b-a),y=normalize(c-b),z=normalize(a-c);return max(max(dot(p-a,vec2(-x.y,x.x)),dot(p-b,vec2(-y.y,y.x))),dot(p-c,vec2(-z.y,z.x)));}
float olho(vec2 e){return max(tri3(e,vec2(-.23,-.14),vec2(.27,.21),vec2(.21,-.13)),-e.y-.125);}
float fecha(vec2 e){return max(abs(length(e-vec2(0,.12))-.22)-.028,e.y+.02);}
float boca(vec2 p,float larg,float alt,float curva,float n){
  float x=p.x/larg;float lado=pow(max(1.-x*x,0.),.38);float meio=curva*(p.x*p.x-larg*larg*.4);
  float topo=meio+alt*.56*lado-alt*.36*lado*max(tri(p.x*n+.5)*1.25-.25,0.),base=meio-alt*.52*lado+alt*.28*lado*max(tri(p.x*n)*1.6-.6,0.);
  return max(max(p.y-topo,base-p.y)*.62,abs(p.x)-larg);}
float rosto(vec2 p){
  if(cara==9)return 1.;
  p-=olhar*.06;vec2 e=vec2(abs(p.x)-.34,p.y-.10),b=p-vec2(0,-.50);
  if(cara==0)return min(olho(e),boca(b,.57,.46,.55,4.4));
  if(cara==1)return min(fecha(e),boca(b,.24,.10,.0,9.));
  if(cara==2){float o=max(max(length(e)-.215,-(length(e)-.095)),-(abs(sin(atan(e.y,e.x)*1.5+.5))*length(e)-.028));return min(o,boca(b,.34,.36,.0,5.6));}
  if(cara==3)return min(p.x<0.?olho(e):fecha(e),boca(b-vec2(.02,0),.52,.40,.62,4.6));
  if(cara==4){vec2 q=e+vec2(0,.02);float v=max(abs(q.y+abs(q.x)*.85-.09)-.062,abs(q.x)-.21);return min(v,boca(b,.57,.54,.50,4.2));}
  return min(max(length(e)-.200,-(length(e)-.060)),length(b/vec2(1.,1.25))-.150);}
// distância suave até o rosto, sem os dentes: só para a luz que vaza dele
float clarao(vec2 p){if(cara==9)return 9.;p-=olhar*.06;vec2 e=vec2(abs(p.x)-.34,p.y-.08);
  float l=cara==0||cara==4?.42:cara==3?.36:cara==1?.18:.16;
  return min(length(e/vec2(1.2,1.))-.12,length(vec2(max(abs(p.x)-l,0.),p.y+.50))-.09);}
vec4 cor(vec2 q){
  vec2 p=(q/res.y-.5*vec2(res.x/res.y,1.))*2.5/zoom+centro;
  float z=1.35,perto=9.;bool ok=false;vec3 P;vec2 m;
  for(int i=0;i<150;i++){P=vec3(p,z);m=mapa(P);perto=min(perto,m.x);if(m.x<.0011){ok=true;break;}z-=m.x*.8;if(z<-1.3)break;}
  if(!ok){float g=exp(-perto*9.5)*.40*aura*smoothstep(1.24,.86,max(abs(p.x-centro.x),abs(p.y-centro.y))*zoom);return vec4(fogo*g,g);}
  vec3 n=normal(P);vec3 L=loc(P),q3=plano(L);
  float osso1=m.y>.5&&m.y<1.5?1.:0.,pip=m.y>1.5?1.:0.,corpo=1.-osso1-pip;
  float aba=corpo*step(.432,L.y);float papelao=corpo*(1.-aba);
  bool frente=papelao>.5&&q3.z>B.z-.02;float f=frente?rosto(L.xy):1.;
  float na=fbm(L*5.),fina=fbm(L*21.),risco=ruido(vec3(L.x*20.+L.y*4.,L.y*2.6-L.x*3.,seed+4.));
  vec3 g=vec3(ruido(L*34.+1.),ruido(L*34.+9.),ruido(L*34.+17.))-.5;n=normalize(n+g*(.07*corpo+.12*osso1+.20*pip));
  float ao=0.,k=1.;for(int i=1;i<6;i++){float h=.05*float(i);ao+=(h-mapa(P+n*h).x)*k;k*=.72;}ao=clamp(1.-ao*2.2,0.,1.);
  float cima=max(dot(n,normalize(vec3(-.45,.75,.62))),0.),baixo=max(dot(n,normalize(vec3(.25,-.9,.35)))-.36,0.)*1.5,bord=pow(1.-max(n.z,0.),2.4);
  // papelão listrado: sete listras na frente, cinco nas laterais
  float u=q3.z>B.z-.02?q3.x/B.x*3.5:abs(q3.x)>B.x-.02?q3.z/B.z*2.5:.0;float li=abs(fract(u*.5+.25)-.5)*2.;
  float cl=smoothstep(.47,.53,li);
  vec3 creme=mix(vec3(.93,.86,.71),vec3(.78,.68,.50),smoothstep(.45,.75,na)*.6);
  vec3 papel=mix(listra*mix(.95,.72,smoothstep(.4,.7,na)),creme,cl)*(.88+.24*fina);
  float gasto=smoothstep(.74,.80,risco)*smoothstep(.48,.66,na+.05);papel=mix(papel,mix(vec3(.05,.045,.05),creme,1.-cl),gasto*.75);
  float quina=min(abs(B.x-abs(q3.x)),abs(-B.y-q3.y));papel=mix(papel,vec3(.045,.04,.045),smoothstep(.030,.012,quina)*smoothstep(.38,.60,na+.2*fina)*.8);
  papel*=mix(.50,1.,smoothstep(.70,.52,q3.y))*mix(.62,1.,smoothstep(-B.y,.1,q3.y));
  vec3 preto=mix(vec3(.040,.042,.050),vec3(.095,.098,.110),na)*(.8+.5*fina);preto=mix(preto,vec3(.80,.72,.57),smoothstep(.016,.0,min(abs(L.y-.435),abs(L.y-.603)))*step(L.y,.600)*smoothstep(.40,.60,na+.1));
  float h=(L.y-.58)/.70;vec3 osso=mix(vec3(.22,.16,.13),vec3(.92,.84,.69),smoothstep(-.02,.45,h));osso=mix(osso,osso*vec3(.60,.48,.40),smoothstep(.48,.72,na)*.7);
  vec3 flor=mix(vec3(.98,.95,.86),vec3(.97,.82,.48),smoothstep(.50,.80,fina)*.45);
  vec3 mat=papel*papelao+preto*aba+osso*.88*osso1+flor*pip;
  vec3 c=mat*(.26+mix(1.20,1.45,1.-papelao)*cima)*mix(.35,1.,ao);
  c+=pow(max(dot(reflect(vec3(0,0,-1),n),normalize(vec3(-.5,.8,.6))),0.),22.)*mix(.10,.30,aba+osso1)*ao;
  c+=fogo*baixo*.22*ao+fogo*bord*.26*(.45+.55*smoothstep(.6,-.6,L.y));
  // rosto: recorte no papelão, com a beirada queimada e a fornalha por dentro
  float d=smoothstep(.006,-.006,f),beira=smoothstep(.050,.036,f+.020*(fina-.5));vec3 forno=mix(fogo,nucleo,smoothstep(.002,-.085,f+.012*(fina-.5)));
  float v=frente?clarao(L.xy):9.;vec3 halo=fogo*exp(-max(v,0.)*10.)*.20;
  if(soFogo>.5){vec3 q=mix(halo*(1.-beira),forno*1.15,d);float a=max(clamp(max(q.r,max(q.g,q.b)),0.,1.),beira*.94);return vec4(q,a);}
  c=c+halo;c=mix(c,vec3(.030,.018,.018),beira*.94);c=mix(c,forno*1.12,d);
  c=c/(1.+max(max(c.r,max(c.g,c.b))-1.,0.)*.55);
  return vec4(pow(clamp(c,0.,1.),vec3(.90)),1);}
void main(){vec4 t=vec4(0);int m=int(aa);for(int i=0;i<m;i++)for(int j=0;j<m;j++){t+=cor(gl_FragCoord.xy+(vec2(i,j)+.5)/float(m)-.5);}t/=float(m*m);frag=vec4(min(t.rgb,vec3(t.a)),t.a);}`;
const hex = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16) / 255);

export function criarCapeta(canvas) {
  const gl = canvas.getContext('webgl2', { alpha: true, premultipliedAlpha: true, preserveDrawingBuffer: true, antialias: false });
  const pr = gl.createProgram();
  for (const [t, src] of [[gl.VERTEX_SHADER, '#version 300 es\nin vec2 p;void main(){gl_Position=vec4(p,0,1);}'], [gl.FRAGMENT_SHADER, FRAG]]) {
    const s = gl.createShader(t); gl.shaderSource(s, src); gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
    gl.attachShader(pr, s);
  }
  gl.linkProgram(pr); gl.useProgram(pr);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const a = gl.getAttribLocation(pr, 'p'); gl.enableVertexAttribArray(a); gl.vertexAttribPointer(a, 2, gl.FLOAT, false, 0, 0);
  const u = n => gl.getUniformLocation(pr, n);
  return function desenhar({ brasa = 'brasa', cara = 'feliz', seed = 0, zoom = .93, incl = 0.06, olhar = [0, 0], centro = [0, .13], aa = 3, aura = 1, soFogo = 0 } = {}) {
    const [f, n, d, l] = BRASAS[brasa].map(hex);
    gl.viewport(0, 0, canvas.width, canvas.height); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT);
    gl.uniform2f(u('res'), canvas.width, canvas.height); gl.uniform3fv(u('fogo'), f); gl.uniform3fv(u('nucleo'), n); gl.uniform3fv(u('fundo'), d); gl.uniform3fv(u('listra'), l);
    gl.uniform1i(u('cara'), CARAS[cara]);
    for (const [k, v] of Object.entries({ seed, zoom, incl, aa, aura, soFogo })) gl.uniform1f(u(k), v);
    gl.uniform2fv(u('olhar'), olhar); gl.uniform2fv(u('centro'), centro); gl.drawArrays(gl.TRIANGLES, 0, 3);
  };
}
