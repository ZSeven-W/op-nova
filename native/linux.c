// GTK 3 host for the shared offline player. The payload follows the ELF image.
#include <gtk/gtk.h>
#include "player.h"

static GtkWidget *canvas;
static int hover=-1, drag=-1, shown=0;
static GdkRectangle hits[5];
static char *title(Label l){return g_strndup((const char*)l.p,l.n);}
static void rgb(cairo_t *cr,U color){
    cairo_set_source_rgb(cr,(color>>16)/255.,((color>>8)&255)/255.,(color&255)/255.);
}
static void box(cairo_t *cr,GdkRectangle b,U color,double r){
    const double q=G_PI/2; int x=b.x,y=b.y,w=b.width,h=b.height;
    cairo_new_sub_path(cr);
    cairo_arc(cr,x+w-r,y+r,r,-q,0);cairo_arc(cr,x+w-r,y+h-r,r,0,q);
    cairo_arc(cr,x+r,y+h-r,r,q,2*q);cairo_arc(cr,x+r,y+r,r,2*q,3*q);
    cairo_close_path(cr);rgb(cr,color);cairo_fill(cr);
}
static void text(cairo_t *cr,int x,int y,int width,int size,U color,const char *s){
    PangoLayout *line=pango_cairo_create_layout(cr);
    PangoFontDescription *font=pango_font_description_from_string("Sans Bold");
    pango_font_description_set_absolute_size(font,size*PANGO_SCALE);
    pango_layout_set_font_description(line,font);pango_layout_set_width(line,width*PANGO_SCALE);
    pango_layout_set_alignment(line,PANGO_ALIGN_CENTER);pango_layout_set_ellipsize(line,PANGO_ELLIPSIZE_END);
    pango_layout_set_text(line,s,-1);rgb(cr,color);cairo_move_to(cr,x,y);pango_cairo_show_layout(cr,line);
    pango_font_description_free(font);g_object_unref(line);
}
static void draw(cairo_t *cr,int n,int x,int y,int w,int h,float yaw,int bg){
    Asset *a=&assets[refs[n]];
    if(a->mesh){
        cairo_surface_t *s=cairo_get_target(cr);
        cairo_surface_flush(s);
        raster(a,yaw,(U*)cairo_image_surface_get_data(s),cairo_image_surface_get_width(s),
               cairo_image_surface_get_height(s),x+w/2,y+h/2,.44f*MIN(w,h));
        cairo_surface_mark_dirty(s);
    }else{
        double sx=(double)w/a->x,sy=(double)h/a->y;
        if(!bg) sx=sy=MIN(sx,sy);
        // Resource blocks need not be aligned. Cairo receives an owned, aligned copy.
        cairo_surface_t *img=cairo_image_surface_create(CAIRO_FORMAT_ARGB32,a->x,a->y);
        if(cairo_surface_status(img)!=CAIRO_STATUS_SUCCESS)invalid();
        memcpy(cairo_image_surface_get_data(img),a->bytes,4ull*a->x*a->y);
        cairo_surface_mark_dirty(img);cairo_save(cr);
        cairo_translate(cr,x+(w-sx*a->x)*.5,y+(h-sy*a->y)*.5);cairo_scale(cr,sx,sy);
        cairo_set_source_surface(cr,img,0,0);cairo_paint(cr);cairo_restore(cr);cairo_surface_destroy(img);
    }
}
static void button(cairo_t *cr,int n,GdkRectangle b,U color,const char *s,const char *sub){
    hits[n]=b;box(cr,b,color,13);
    box(cr,(GdkRectangle){b.x+2,b.y+2,b.width-4,b.height-4},hover==n?0x343958:0x14182e,11);
    text(cr,b.x,b.y+(sub?9:b.height/2-12),b.width,17,color,s);
    if(sub)text(cr,b.x,b.y+39,b.width,13,0xd2d9f0,sub);
}
static gboolean paint(GtkWidget *widget,cairo_t *target,gpointer data){
    int w=gtk_widget_get_allocated_width(widget),h=gtk_widget_get_allocated_height(widget);
    if(w<600||h<420)return FALSE;
    cairo_surface_t *image=cairo_image_surface_create(CAIRO_FORMAT_RGB24,w,h);
    if(cairo_surface_status(image)!=CAIRO_STATUS_SUCCESS)invalid();
    cairo_t *cr=cairo_create(image);rgb(cr,0x101329);cairo_paint(cr);
    memset(hits,0,sizeof hits);
    char buf[2304];
    if(playing){
        int *state=rows[idx],wave=state[3],pad=w/18;
        draw(cr,0,0,0,w,h,0,1);
        draw(cr,1,pad,119,w/2-pad-24,h-285,.77f,0);
        draw(cr,2+wave,w/2+24,119,w/2-pad-24,h-285,-.77f,0);
        g_snprintf(buf,sizeof buf,"%s %d / %d %s  ·  %s %d / %d",ui[UI_WAVE],wave+1,waves,ui[UI_WAVE_END],ui[UI_TURN],state[4],rounds);
        box(cr,(GdkRectangle){w/2-150,12,300,42},0x12172a,14);text(cr,w/2-148,21,296,17,0xffffff,buf);
        for(int i=0;i<2;i++){
            int x=i?w/2+38:pad,bw=w/2-pad-38,now=i?state[1]:hp,full=i?cap[wave]:maxhp;
            U color=i?0xff7799:0x72edff;
            char *label=title(i?enemies[wave]:hero);
            g_snprintf(buf,sizeof buf,"%s    %d / %d",label,now,full);g_free(label);
            text(cr,x,63,bw,18,0xffffff,buf);box(cr,(GdkRectangle){x,94,bw,9},0x32374f,4);
            if(now>0)box(cr,(GdkRectangle){x,94,MAX(8,bw*now/full),9},color,4);
        }
        if(result()){
            g_snprintf(buf,sizeof buf,"%s · %s",ui[result()>0?UI_VICTORY:UI_DEFEAT],ui[result()>0?UI_AGAIN:UI_RESTART]);
            button(cr,3,(GdkRectangle){w/2-154,h-113,308,64},0xb6a1ff,buf,NULL);
        }
        else{
            g_snprintf(buf,sizeof buf,"%s %d / 5  ·  %s %d",ui[UI_ENERGY],state[2],ui[UI_NEXT_HIT],state[5]);
            text(cr,0,h-137,w,16,0xffffff,buf);
            int bw=(w-2*pad-24)/3;U colors[]={0x70eaff,0x89ecc4,0xcab0ff};
            for(int i=0;i<3;i++){
                char *skill=title(cards[i].name);
                g_snprintf(buf,sizeof buf,"%d  %s",i+1,skill);g_free(skill);
                char info[1024];
                g_snprintf(info,sizeof info,"%s %d   %s %d   %s %+d",ui[UI_DAMAGE],cards[i].damage,ui[UI_SHIELD],cards[i].guard,ui[UI_ENERGY],cards[i].energy);
                button(cr,i,(GdkRectangle){pad+i*(bw+12),h-94,bw,70},state[i+7]<0?0x747893:colors[i],buf,info);
            }
        }
        button(cr,4,(GdkRectangle){w-119,13,94,40},0xc6cbec,ui[UI_RESTART],NULL);
    }else{
        char *label=title(assets[refs[position]].name);
        g_snprintf(buf,sizeof buf,"%s    ·    %d / %d",label,position+1,count);g_free(label);
        text(cr,0,18,w,20,0xffffff,buf);draw(cr,position,30,65,w-60,h-162,angle,0);
        button(cr,0,(GdkRectangle){38,h-75,158,48},0xbaacff,ui[UI_PREV_ASSET],NULL);
        button(cr,1,(GdkRectangle){w-196,h-75,158,48},0xbaacff,ui[UI_NEXT_ASSET],NULL);
    }
    cairo_destroy(cr);cairo_set_source_surface(target,image,0,0);cairo_paint(target);cairo_surface_destroy(image);
    shown=1;return TRUE;
}
static int hit(int x,int y){
    for(int i=0;i<5;i++){GdkRectangle r=hits[i];if(x>=r.x&&x<r.x+r.width&&y>=r.y&&y<r.y+r.height)return i;}
    return -1;
}
static gboolean input(GtkWidget *w,GdkEvent *e,gpointer data){
    if(e->type==GDK_KEY_PRESS){
        guint k=e->key.keyval;
        if(k==GDK_KEY_r||k==GDK_KEY_R||(k==GDK_KEY_Return&&result()))reset();
        else if(playing&&k>=GDK_KEY_1&&k<=GDK_KEY_3)act(k-GDK_KEY_1);
        else if(!playing&&(k==GDK_KEY_Left||k==GDK_KEY_Right))act(k==GDK_KEY_Right);
        else return FALSE;
    }else if(e->type==GDK_BUTTON_PRESS){
        int n=hit(e->button.x,e->button.y);
        if(n>=3)reset();else if(n>=0)act(n);else if(!playing)drag=e->button.x;
    }else if(e->type==GDK_BUTTON_RELEASE){drag=-1;return FALSE;}
    else if(e->type==GDK_MOTION_NOTIFY){
        int n=hit(e->motion.x,e->motion.y);
        if(drag>=0){angle+=(e->motion.x-drag)*.011;drag=e->motion.x;}
        else if(n==hover)return FALSE;
        hover=n;
    }else return FALSE;
    gtk_widget_queue_draw(canvas);return TRUE;
}
static gboolean done(gpointer data){gtk_main_quit();return G_SOURCE_REMOVE;}
int main(int argc,char **argv){
    int test=argc==2&&!strcmp(argv[1],"--self-test");
    GMappedFile *file=g_mapped_file_new("/proc/self/exe",FALSE,NULL);if(!file)return 2;
    parse((const unsigned char*)g_mapped_file_get_contents(file),g_mapped_file_get_length(file));
    gtk_init(NULL,NULL);
    GtkWidget *win=gtk_window_new(GTK_WINDOW_TOPLEVEL);
    char *heading=title(name);gtk_window_set_title(GTK_WINDOW(win),heading);g_free(heading);
    gtk_window_set_default_size(GTK_WINDOW(win),1100,720);
    canvas=gtk_drawing_area_new();gtk_widget_set_size_request(canvas,760,550);gtk_container_add(GTK_CONTAINER(win),canvas);
    gtk_widget_add_events(canvas,GDK_BUTTON_PRESS_MASK|GDK_BUTTON_RELEASE_MASK|GDK_POINTER_MOTION_MASK);
    g_signal_connect(canvas,"draw",G_CALLBACK(paint),NULL);
    g_signal_connect(canvas,"event",G_CALLBACK(input),NULL);
    g_signal_connect(win,"key-press-event",G_CALLBACK(input),NULL);
    g_signal_connect(win,"destroy",G_CALLBACK(gtk_main_quit),NULL);
    gtk_widget_show_all(win);
    if(test)g_timeout_add(1000,done,NULL);
    gtk_main();
    int status=test?(shown?replay():4):0;g_mapped_file_unref(file);return status;
}
