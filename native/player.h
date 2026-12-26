// Shared offline game payload reader, turn resolution and software renderer.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <windowsx.h>
#include <wchar.h>
#endif
typedef uint32_t U;
typedef struct { const unsigned char *p; int n; } Label;
typedef struct { Label name; int mesh,x,y; const unsigned char *bytes; } Asset;
typedef struct { Label name; int damage,guard,heal,energy; } Card;
typedef struct { float x,y,z; U color; } Point;
static const unsigned char *ptr,*end;
static int playing,maxhp,hp,rounds,waves,cap[5],nrows,trace[40],steps,count,unique,idx,position;
static int (*rows)[10],*refs;
static Asset *assets;
static Label name,hero,enemies[5];
static Card cards[3];
static float angle=-.47f;
static int previous=-1,loss,damage;

static void invalid(void){fputs("Invalid OP Nova resource block.\n",stderr);exit(2);}
static const unsigned char *take(size_t n){
    if(n>(size_t)(end-ptr))invalid();
    const unsigned char *v=ptr;ptr+=n;return v;
}
static int number(void){int32_t x;memcpy(&x,take(4),4);return x;}
static int bounded(int lo,int hi){int n=number();if(n<lo||n>hi)invalid();return n;}
static Label label(void){int n=bounded(0,2048);return (Label){take((size_t)n),n};}
static void reset(void){idx=position=0;hp=maxhp;previous=-1;angle=-.47f;}
// Optional localized text block. New players also read the original payload.
enum UiWord { UI_WAVE, UI_WAVE_END, UI_TURN, UI_ENERGY, UI_NEXT_HIT, UI_VICTORY, UI_DEFEAT, UI_AGAIN,
    UI_RESTART, UI_PREV_ASSET, UI_NEXT_ASSET, UI_DAMAGE, UI_SHIELD, UI_TAKEN, UI_DMG, UI_GUARD, UI_HEAL, UI_ROTATE_VIEW, UI_COUNT };
static char ui[UI_COUNT][256]={"第","波","回合","能量","敌方下击","战斗胜利","防线失守","再战一局","重新开始","上一件","下一件","伤害","护盾","承伤","伤","防","疗","拖动旋转"};
#ifdef _WIN32
static wchar_t wide_ui[UI_COUNT][256];
#endif
static void parse(const unsigned char *data,size_t size){
    uint64_t start=0;
    if(size<16||memcmp(data+size-8,"OPFORGE1",8))invalid();
    memcpy(&start,data+size-16,8);if(start>=size-16)invalid();
    ptr=data+start;end=data+size-16;name=label();playing=bounded(0,1);
    if(playing){
        hero=label();maxhp=bounded(1,999);rounds=bounded(1,40);waves=bounded(1,5);
        for(int i=0;i<waves;i++){enemies[i]=label();cap[i]=bounded(1,999);}
        for(int i=0;i<3;i++){
            cards[i].name=label();cards[i].damage=bounded(0,300);cards[i].guard=bounded(0,300);
            cards[i].heal=bounded(0,300);cards[i].energy=bounded(-5,5);
        }
        nrows=bounded(1,180000);rows=malloc(nrows*sizeof(*rows));if(!rows)invalid();
        memcpy(rows,take(nrows*sizeof(*rows)),nrows*sizeof(*rows));
        for(int i=0;i<nrows;i++){
            if(rows[i][3]<0||rows[i][3]>=waves)invalid();
            for(int c=7;c<10;c++)if(rows[i][c]<-1||rows[i][c]>=nrows)invalid();
        }
        steps=bounded(1,40);for(int i=0;i<steps;i++)trace[i]=bounded(1,3)-1;
    }
    count=bounded(1,65535);if(playing&&count!=waves+2)invalid();
    refs=malloc(count*sizeof(int));if(!refs)invalid();
    for(int i=0;i<count;i++)refs[i]=number();
    unique=bounded(1,count);assets=calloc(unique,sizeof(Asset));if(!assets)invalid();
    for(int i=0;i<count;i++)if(refs[i]<0||refs[i]>=unique)invalid();
    for(int i=0;i<unique;i++){
        Asset *a=assets+i;a->name=label();a->mesh=bounded(0,1);
        if(a->mesh){
            a->x=bounded(1,4000000);a->y=bounded(3,36000000);if(a->y%3)invalid();
            a->bytes=take(36ull*a->x+4ull*a->y);
        }else{
            a->x=bounded(1,8192);a->y=bounded(1,8192);a->bytes=take(4ull*a->x*a->y);
        }
    }
    if(ptr<end){
        bounded(UI_COUNT,UI_COUNT);
        for(int i=0;i<UI_COUNT;i++){
            Label s=label();
            if(s.n>=sizeof ui[i])invalid();
            memcpy(ui[i],s.p,s.n);ui[i][s.n]=0;
        }
    }
    if(ptr!=end)invalid();
#ifdef _WIN32
    for(int i=0;i<UI_COUNT;i++)
        if(!MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,ui[i],-1,wide_ui[i],256))invalid();
#endif
    reset();
}
static int result(void){return playing?(hp==0?-1:rows[idx][6]):0;}
static void act(int slot){
    if(!playing){position=(position+count+(slot>0?1:-1))%count;angle=-.47f;return;}
    if(result()||slot<0||slot>2)return;
    int *old=rows[idx],next=old[slot+7];if(next<0)return;
    Card card=cards[slot];loss=old[5]-card.guard;
    if(loss<0||rows[next][1]==0||rows[next][3]!=old[3])loss=0;
    damage=old[1]<card.damage?old[1]:card.damage;
    hp+=card.heal;if(hp>maxhp)hp=maxhp;
    hp-=loss;if(hp<0)hp=0;
    idx=next;previous=slot;
}
static inline unsigned channel(float n){return !(n>0)?0:n>=1?255:(unsigned)(255.f*n);}
static inline int clampi(float n,int limit){return !(n>0)?0:n>=limit?limit:(int)n;}
// Orthographic projection with per-pixel depth and per-face averaged material response.
static void raster(const Asset *a,float yaw,U *pixels,int w,int h,int cx,int cy,float radius){
    float *z=malloc(sizeof(float)*(size_t)w*h);
    Point *v=malloc(sizeof(Point)*a->x);if(!z||!v)invalid();
    for(int i=0;i<w*h;i++)z[i]=-10.f;
    float s=sinf(yaw),c=cosf(yaw);
    for(int i=0;i<a->x;i++){
        float p[9];memcpy(p,a->bytes+i*36,36);
        for(int j=0;j<9;j++)if(!isfinite(p[j]))invalid();
        float x=c*p[0]+s*p[2],t=-s*p[0]+c*p[2],y=.984f*p[1]-.179f*t;
        float nx=c*p[3]+s*p[5],nz=-s*p[3]+c*p[5];
        float lum=.56f+.51f*fmaxf(0.f,-.42f*nx+.72f*p[4]+.52f*nz);
        float gloss=.21f*powf(fmaxf(0.f,-.23f*nx+.45f*p[4]+.86f*nz),30.f);
        U color=channel(lum*p[6]+gloss)<<16|channel(lum*p[7]+gloss)<<8|channel(lum*p[8]+gloss);
        v[i]=(Point){cx+x*radius,cy-y*radius,.179f*p[1]+.984f*t,color};
    }
    for(int i=0;i<a->y;i+=3){
        U f[3];memcpy(f,a->bytes+36*a->x+4*i,12);
        if(f[0]>=(U)a->x||f[1]>=(U)a->x||f[2]>=(U)a->x)invalid();
        Point A=v[f[0]],B=v[f[1]],C=v[f[2]];
        float bx=B.x-A.x,by=B.y-A.y,dx=C.x-A.x,dy=C.y-A.y;
        float area=bx*dy-by*dx;if(fabsf(area)<.0001f)continue;
        int x0=clampi(fminf(A.x,fminf(B.x,C.x)),w-1),x1=clampi(fmaxf(A.x,fmaxf(B.x,C.x))+1,w-1);
        int y0=clampi(fminf(A.y,fminf(B.y,C.y)),h-1),y1=clampi(fmaxf(A.y,fmaxf(B.y,C.y))+1,h-1);
        float inv=1.f/area;
        U color=0;for(int k=0;k<=16;k+=8)color|=((((A.color>>k)&255)+((B.color>>k)&255)+((C.color>>k)&255))/3)<<k;
        for(int y=y0;y<=y1;y++)for(int x=x0;x<=x1;x++){
            float u=((x+.5f-A.x)*dy-(y+.5f-A.y)*dx)*inv,b=((y+.5f-A.y)*bx-(x+.5f-A.x)*by)*inv;
            if(u<0||b<0||u+b>1.f)continue;
            float depth=A.z+u*(B.z-A.z)+b*(C.z-A.z);
            int j=y*w+x;if(depth>z[j]){z[j]=depth;pixels[j]=color;}
        }
    }
    free(z);free(v);
}
static int replay(void){
    if(playing){
        for(int i=0;i<steps;i++)act(trace[i]);
        if(result()!=1)return 3;
        printf("turn=%d hp=%d result=%d\n",rows[idx][4],hp,result());
    }
    reset();return 0;
}
