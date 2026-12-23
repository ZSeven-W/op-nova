// OP Forge portable Win32 player. No network, WebView or redistributable runtime.
// Build on a Unix host with -DTEST_PLAYER to exercise the binary reader and rasterizer.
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

static void invalid(void){fputs("Invalid OP Forge resource block.\n",stderr);exit(2);}
static const unsigned char *take(size_t n){
    if(n>(size_t)(end-ptr))invalid();
    const unsigned char *v=ptr;ptr+=n;return v;
}
static int number(void){int32_t x;memcpy(&x,take(4),4);return x;}
static int bounded(int lo,int hi){int n=number();if(n<lo||n>hi)invalid();return n;}
static Label label(void){int n=bounded(0,2048);return (Label){take((size_t)n),n};}
static void reset(void){idx=position=0;hp=maxhp;previous=-1;angle=-.47f;}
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
    if(ptr!=end)invalid();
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
#ifdef _WIN32
static int w,h,hover=-1,dragging,lastX;
static RECT hits[5];
static HDC dc;
static U *pixels;
static void str(Label label,wchar_t *s){
    int n=MultiByteToWideChar(CP_UTF8,0,(const char*)label.p,label.n,s,2048);s[n]=0;
}
static COLORREF rgb(U value){return RGB(value>>16,(value>>8)&255,value&255);}
static void box(int x,int y,int width,int height,U color,int radius){
    HBRUSH b=CreateSolidBrush(rgb(color));HGDIOBJ old=SelectObject(dc,b);
    RoundRect(dc,x,y,x+width,y+height,radius,radius);
    SelectObject(dc,old);DeleteObject(b);
}
static void text(const wchar_t *s,int x,int y,int width,int height,int size,U color,int bold){
    RECT r={x,y,x+width,y+height};
    HFONT font=CreateFontW(-size,0,0,0,bold?650:400,0,0,0,DEFAULT_CHARSET,0,0,CLEARTYPE_QUALITY,0,L"Microsoft YaHei UI");
    HGDIOBJ prior=SelectObject(dc,font);
    SetTextColor(dc,rgb(color));DrawTextW(dc,s,-1,&r,DT_SINGLELINE|DT_CENTER|DT_VCENTER|DT_END_ELLIPSIS|DT_NOPREFIX);
    SelectObject(dc,prior);DeleteObject(font);
}
static HBITMAP bitmap(int x,int y,void **p){
    BITMAPINFO info={0};info.bmiHeader.biSize=sizeof(BITMAPINFOHEADER);
    info.bmiHeader.biWidth=x;info.bmiHeader.biHeight=-y;info.bmiHeader.biPlanes=1;
    info.bmiHeader.biBitCount=32;info.bmiHeader.biCompression=BI_RGB;
    return CreateDIBSection(dc,&info,DIB_RGB_COLORS,p,0,0);
}
static void draw(int n,int x,int y,int width,int height,float yaw,int bg){
    Asset *a=&assets[refs[n]];
    if(a->mesh){
        GdiFlush();raster(a,yaw,pixels,w,h,x+width/2,y+height/2,.43f*min(width,height));
    }else{
        void *src=0;HBITMAP img=bitmap(a->x,a->y,&src);if(!src)invalid();
        memcpy(src,a->bytes,4ull*a->x*a->y);
        HDC tmp=CreateCompatibleDC(dc);HGDIOBJ old=SelectObject(tmp,img);
        if(!bg){
            double scale=fmin((double)width/a->x,(double)height/a->y);
            int x2=(int)(a->x*scale),y2=(int)(a->y*scale);
            x+=(width-x2)/2;y+=(height-y2)/2;width=x2;height=y2;
        }
        AlphaBlend(dc,x,y,width,height,tmp,0,0,a->x,a->y,(BLENDFUNCTION){AC_SRC_OVER,0,255,AC_SRC_ALPHA});
        SelectObject(tmp,old);DeleteObject(img);DeleteDC(tmp);
    }
}
static void button(int n,int x,int y,int bw,int bh,U color,const wchar_t *title,const wchar_t *sub){
    hits[n]=(RECT){x,y,x+bw,y+bh};
    box(x,y,bw,bh,color,24);box(x+2,y+2,bw-4,bh-4,hover==n?0x353955:0x14182e,22);
    text(title,x+7,y+2,bw-14,sub?bh/2:bh,sub?20:18,color,1);
    if(sub)text(sub,x+5,y+bh/2,bw-10,bh/2-4,14,0xc0c9e9,0);
}
static void paint(HDC target){
    if(w<200||h<200)return;
    dc=CreateCompatibleDC(target);HBITMAP frame=bitmap(w,h,(void**)&pixels);if(!pixels)invalid();
    HGDIOBJ old=SelectObject(dc,frame);SelectObject(dc,GetStockObject(NULL_PEN));SetBkMode(dc,TRANSPARENT);
    memset(hits,0,sizeof hits);box(0,0,w,h,0x101329,0);
    wchar_t a[2049],buf[2304];
    if(playing){
        int *r=rows[idx],wave=r[3],endState=result();
        draw(0,0,0,w,h,0,1);
        int pad=w/18;
        draw(1,pad,136,w/2-pad-20,h-318,.77f,0);draw(2+wave,w/2+20,136,w/2-pad-20,h-318,-.77f,0);
        box(w/2-165,14,330,48,0x11152b,26);
        swprintf(buf,2304,L"第 %d / %d 波     ·     回合 %d / %d",wave+1,waves,r[4],rounds);
        text(buf,w/2-165,14,330,48,18,0xf5f6fc,1);
        for(int i=0;i<2;i++){
            int x=i?w/2+50:pad,bw=w/2-50-pad,now=i?r[1]:hp,full=i?cap[wave]:maxhp;
            U color=i?0xff7199:0x6de7ff;
            str(i?enemies[wave]:hero,a);swprintf(buf,2304,L"%ls     %d / %d",a,now,full);
            text(buf,x,66,bw,39,19,color,1);box(x,109,bw,9,0x44465b,8);
            if(now>0)box(x,109,bw*now/full,9,color,8);
        }
        if(previous>=0){
            swprintf(buf,2304,L"伤害 %d     ·     承伤 %d",damage,loss);
            text(buf,0,h-200,w,34,16,0xffffff,0);
        }
        box(w/2-167,h-163,334,40,0x10152c,26);
        if(endState){
            text(endState>0?L"战斗胜利":L"防线失守",w/2-160,h-163,320,40,22,0xffffff,1);
            button(3,w/2-105,h-100,210,62,0xb9a5ff,L"再战一局",0);
        }else{
            swprintf(buf,2304,L"能量 %d / 5     ·     敌方下击 %d",r[2],r[5]);
            text(buf,w/2-160,h-163,320,40,17,0xffffff,1);
            const U palette[]={0x73dfff,0x8aefc5,0xc6adff};
            int bw=(w-2*pad-28)/3;
            for(int i=0;i<3;i++){
                Card c=cards[i];str(c.name,a);
                swprintf(buf,2304,L"伤%d  防%d  疗%d    能量%+d",c.damage,c.guard,c.heal,c.energy);
                button(i,pad+i*(bw+14),h-107,bw,83,r[7+i]<0?0x7e83a2:palette[i],a,buf);
            }
        }
        button(4,w-120,14,96,39,0xb0bbdb,L"重开 R",0);
    }else{
        draw(position,22,50,w-44,h-144,angle,0);str(assets[refs[position]].name,a);
        swprintf(buf,2304,L"%ls    ·    %d / %d",a,position+1,count);text(buf,0,10,w,46,21,0xffffff,1);
        button(0,38,h-78,146,52,0xb4a1ff,L"上一件",0);button(1,w-184,h-78,146,52,0xb4a1ff,L"下一件",0);
        if(assets[refs[position]].mesh)text(L"拖动旋转",w/2-70,h-78,140,52,15,0xb1b5d2,0);
    }
    BitBlt(target,0,0,w,h,dc,0,0,SRCCOPY);SelectObject(dc,old);DeleteObject(frame);DeleteDC(dc);
}
static int hit(int x,int y){for(int i=0;i<5;i++)if(PtInRect(&hits[i],(POINT){x,y}))return i;return -1;}
static LRESULT CALLBACK window(HWND hwnd,UINT msg,WPARAM key,LPARAM pos){
    int x=GET_X_LPARAM(pos),y=GET_Y_LPARAM(pos);
    switch(msg){
    case WM_GETMINMAXINFO: ((MINMAXINFO*)pos)->ptMinTrackSize=(POINT){760,550};return 0;
    case WM_SIZE: w=LOWORD(pos);h=HIWORD(pos);break;
    case WM_PAINT:{PAINTSTRUCT ps;HDC target=BeginPaint(hwnd,&ps);paint(target);EndPaint(hwnd,&ps);return 0;}
    case WM_ERASEBKGND:return 1;
    case WM_LBUTTONDOWN:{
        int i=hit(x,y);if(i>=3)reset();else if(i>=0)act(i);
        else if(!playing){dragging=1;lastX=x;SetCapture(hwnd);}break;}
    case WM_LBUTTONUP: if(dragging)ReleaseCapture();dragging=0;return 0;
    case WM_MOUSEMOVE:{
        int i=hit(x,y);if(dragging){angle+=(x-lastX)*.011f;lastX=x;}
        else if(i==hover)return 0;hover=i;break;}
    case WM_KEYDOWN:
        if(pos&(1L<<30))return 0;
        if(key=='R'||(key==VK_RETURN&&result()))reset();
        else if(playing&&key>='1'&&key<='3')act((int)key-'1');
        else if(!playing&&(key==VK_LEFT||key==VK_RIGHT))act(key==VK_LEFT?0:1);
        break;
    case WM_DESTROY:PostQuitMessage(0);return 0;
    default:return DefWindowProcW(hwnd,msg,key,pos);
    }
    InvalidateRect(hwnd,0,FALSE);return 0;
}
int WINAPI wWinMain(HINSTANCE instance,HINSTANCE prior,PWSTR cmd,int show){
    (void)prior;
    wchar_t path[32768],title[2049];if(!GetModuleFileNameW(0,path,32768))return 2;
    HANDLE file=CreateFileW(path,GENERIC_READ,FILE_SHARE_READ,0,OPEN_EXISTING,0,0);
    if(file==INVALID_HANDLE_VALUE)return 2;
    LARGE_INTEGER len;if(!GetFileSizeEx(file,&len))return 2;
    HANDLE mapping=CreateFileMappingW(file,0,PAGE_READONLY,0,0,0);if(!mapping)return 2;
    const unsigned char *data=MapViewOfFile(mapping,FILE_MAP_READ,0,0,0);if(!data)return 2;
    parse(data,(size_t)len.QuadPart);str(name,title);
    SetProcessDPIAware();
    WNDCLASSW wc={0};wc.hInstance=instance;wc.hCursor=LoadCursorW(NULL,MAKEINTRESOURCEW(32512));wc.lpfnWndProc=window;
    wc.lpszClassName=L"OPForgePlayer";wc.style=CS_HREDRAW|CS_VREDRAW;
    if(!RegisterClassW(&wc))return 4;
    HWND hwnd=CreateWindowW(wc.lpszClassName,title,WS_OVERLAPPEDWINDOW,CW_USEDEFAULT,CW_USEDEFAULT,1060,740,0,0,instance,0);
    if(!hwnd)return 4;
    ShowWindow(hwnd,show);UpdateWindow(hwnd);
    if(wcsstr(cmd,L"--self-test")){
        int rc=replay();InvalidateRect(hwnd,0,FALSE);UpdateWindow(hwnd);DestroyWindow(hwnd);return rc;
    }
    MSG msg;while(GetMessageW(&msg,0,0,0)>0){TranslateMessage(&msg);DispatchMessageW(&msg);}return 0;
}
#elif defined(TEST_PLAYER)
int main(int argc,char **argv){
    if(argc!=2)return 1;
    FILE *f=fopen(argv[1],"rb");if(!f)return 2;
    fseek(f,0,SEEK_END);long n=ftell(f);rewind(f);unsigned char *data=malloc(n);
    if(!data||fread(data,1,n,f)!=(size_t)n)return 2;fclose(f);parse(data,(size_t)n);
    for(int i=0;i<unique;i++)if(assets[i].mesh){
        U *image=calloc(512*512,4);raster(assets+i,angle,image,512,512,256,256,210);
        int total=0;for(int j=0;j<512*512;j++)total+=image[j]!=0;
        printf("rendered %d pixels\n",total);free(image);if(!total)return 5;
    }
    return replay();
}
#endif
