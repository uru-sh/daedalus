// Brightness into dots, and the river. One dot is compared with an 8x8 Bayer threshold and takes one
// of the two inks on either side of its brightness. The river is the sky above it, bent by waves.
export const VERTEX = `#version 300 es
void main(){gl_Position=vec4(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.,0,1);}`

export const FRAGMENT = `#version 300 es
precision highp float;precision highp int;
// light: brightness, and under it what the river mirrors. marks: what a dot is. ours: what is drawn
// over it. noise. clear: how much of the picture is left beside words and at its edges.
uniform sampler2D light,marks,ours,noise,clear;
uniform vec2 size,shown;uniform float from,down,horizon,F,cx,H,t,sun,glint,near,glintInk,lampOn,beam,reach,night,skyInks,landInks;
uniform vec2 lamp;uniform vec3 sky0,sky1,sky2,sky3,land0,land1,land2,sunInk,gold,grey1,grey2;uniform vec4 skyAt;uniform vec3 landAt;
out vec4 o;
float smoothNoise(vec2 p,float s){vec2 i=floor(p),f=p-i;f=f*f*(3.-2.*f);return texture(noise,(i+f+.5+vec2(s*37.,s*17.))/256.).r;}
float bayer(ivec2 p){int x=p.x&7,y=p.y&7,v=0,q=x^y;for(int i=0;i<3;i++){v|=((q>>i)&1)<<(5-2*i);v|=((y>>i)&1)<<(4-2*i);}return(float(v)+.5)/64.;}
vec3 ink(float v,float th,vec3 a,vec3 b,vec3 c,vec3 d,vec4 s,float n){
 if(n<2.5)return (v-s.x)/(s.y-s.x)>th?b:a;
 if(n<3.5){if(v>s.y)return (v-s.y)/(s.z-s.y)>th?c:b;return (v-s.x)/(s.y-s.x)>th?b:a;}
 if(v>s.z)return (v-s.z)/(s.w-s.z)>th?d:c;if(v>s.y)return (v-s.y)/(s.z-s.y)>th?c:b;return (v-s.x)/(s.y-s.x)>th?b:a;}
float lampBeam(ivec2 p,int depth){if(beam*lampOn<.5||depth<9)return 0.;float x=float(p.x)-lamp.x,d=abs(x);if(d<4.)return 0.;
 float y=float(p.y)-lamp.y+(x<0.?d:-d)*.06,w=1.5+d*.045;return exp(-y*y/(w*w))*exp(-d/reach)*(night>.5?.62:.3);}
void main(){
 ivec2 p=ivec2(int(gl_FragCoord.x+from),int(shown.y-gl_FragCoord.y+down));float th=bayer(p);
 if(texture(clear,vec2(gl_FragCoord.x,shown.y-gl_FragCoord.y)/shown).r<=th*.98+.01){o=vec4(0);return;}
 vec3 k=texelFetch(marks,p,0).rgb*255.+.5;int code=int(k.r),depth=code>>4,what=(code&2)/2;
 float L=texelFetch(light,p,0).g*1.3,land=float(int(k.g)>>5)/7.,golden=float(int(k.b)>>5)/7.;
 if((code&4)!=0){what=lampOn>.5?2:3;L=1.;}
 L+=lampBeam(p,depth);
 vec4 mine=texelFetch(ours,p,0);if(mine.a>.5&&depth>=int(mine.b*255.+.5)){L=mine.r*1.3;what=int(mine.g*255.+.5);land=1.;}
 else if((code&8)!=0){
  float r=float(p.y)-horizon,x=float(p.x),y=float(p.y),z=H*F/(r+.55),X=(x+.5-cx)/F*z;
  float dz=z*z/(H*F),f1=clamp(.605/dz,0.,1.),f2=clamp(1.87/dz,0.,1.);
  float swell=(smoothNoise(vec2(X*.018+t*.05,z*.05-t*.12),31.)*.67+smoothNoise(vec2(X*.037+t*.1+17.,z*.1-t*.24+9.),32.)*.33-.5)*1.1;
  float wave=f2<.03?0.:(smoothNoise(vec2(X*.085+t*.2+smoothNoise(vec2(X*.03,z*.05),3.)*2.,z*.27-t*.5),41.)-.5)*f2;
  float ripple=f1<.03?0.:(smoothNoise(vec2(X*.33-t*.4,z*.9-t*.9+smoothNoise(vec2(X*.1,z*.1),8.)*3.),43.)-.5)*f1;
  float streak=f1>.97?0.:(smoothNoise(vec2(x*.07+t*.4,y*.93+t*.2),45.)+smoothNoise(vec2(x*.17-t*.3,y*.93),46.)-1.)*(1.-f1)*.55;
  float slope=swell*.35+wave*.75+ripple*.75+streak,reach=5.+r*.42;
  ivec2 s=ivec2(int(clamp(x+slope*(3.+r*.22),0.,size.x-1.)),int(clamp(horizon-1.-r*.92-abs(slope)*reach*1.6-slope*reach*.5,0.,horizon-1.)));
  vec3 m=texelFetch(marks,s,0).rgb*255.+.5;int c=int(m.r);bool under=(c&1)!=0;
  float v=(under?texelFetch(light,s+ivec2(0,int(size.y)),0).g:texelFetch(light,s,0).g)*1.3+lampBeam(s,c>>4);
  land=float(under?(int(m.g)>>2)&7:int(m.g)>>5)/7.;golden=float(int(m.b)>>5)/7.;what=0;
  if((c&4)!=0){what=lampOn>.5?2:3;v=1.3;}
  vec4 q=texelFetch(ours,s,0);if(q.a>.5){v=q.r*1.3;what=int(q.g*255.+.5);land=1.;if(what==3)what=0;}
  float span=size.y-horizon;v=v*mix(1.,near,smoothstep(0.,span*.95,r))*.88+slope*.42;
  float wind=smoothstep(.5,.72,smoothNoise(vec2(X*.004+3.,log(z)*3.1),51.)*.6+smoothNoise(vec2(X*.008+20.,log(z)*6.2+9.),52.)*.4);
  L=v+wind*.1*(1.-smoothstep(0.,span*.8,r));
  if(what>=2&&smoothNoise(vec2(x*.4,r*1.1-t*1.4),63.)<.32)what=0;
  if(sun>=0.){float dx=(x-sun+slope*20.)/(4.+r*.2),g=exp(-dx*dx);
   float spark=smoothNoise(vec2(X*(.5+30./z)*1.1+t,r*1.25-t*2.),61.)*.7+.3*smoothNoise(vec2(floor(x*.5)*7.3,y*3.7),7.);
   if(spark>1.04-g*glint*.56){if(glintInk>.5)what=1;else L=1.1;}else L+=g*.28;}
 }
 vec3 c;if(what==1)c=sunInk;else if(what==2)c=gold;else if(what==3)c=land0;else if(what==4)c=landInks>2.5?land2:land1;else if(what==5)c=sky2;
 else{L=clamp(L,0.,1.);
  if(land>(land>.98?0.:bayer(p+ivec2(5,3))))c=ink(L,th,land0,land1,land2,land2,vec4(landAt,9.),landInks);
  else{bool g=golden>(golden>.98?0.:bayer(p+ivec2(2,6)));c=ink(L,th,sky0,g?sky1:grey1,g?sky2:grey2,sky3,skyAt,skyInks);}}
 o=vec4(c,1);}`
