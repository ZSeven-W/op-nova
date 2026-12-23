package studio.opforge;

import android.app.Activity;
import android.os.Bundle;
import android.opengl.GLES30;
import android.opengl.GLSurfaceView;
import android.opengl.Matrix;
import android.graphics.BitmapFactory;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.widget.*;
import android.view.*;
import android.util.TypedValue;
import org.json.*;
import java.io.*;
import java.nio.*;
import javax.microedition.khronos.opengles.GL10;
import javax.microedition.khronos.egl.EGLConfig;
import static android.opengl.GLES30.*;

public final class Player extends Activity {
    JSONArray items;
    FrameLayout content;
    TextView label;
    int index;
    int dp(int d){return Math.round(getResources().getDisplayMetrics().density*d);}
    byte[] read(String name) throws Exception {
        try(InputStream in=getAssets().open(name);ByteArrayOutputStream out=new ByteArrayOutputStream()){
            byte[] b=new byte[65536];int n;
            while((n=in.read(b))>0)out.write(b,0,n);
            return out.toByteArray();
        }
    }
    @Override public void onCreate(Bundle state){
        super.onCreate(state);
        try{
            if(java.util.Arrays.asList(getAssets().list("")).contains("battle.json")){launchBattle();return;}
            items=new JSONObject(new String(read("index.json"),"UTF-8")).getJSONArray("items");
            LinearLayout root=new LinearLayout(this);root.setOrientation(LinearLayout.VERTICAL);
            root.setBackgroundColor(0xff141522);
            root.setOnApplyWindowInsetsListener((v,ins)->{
                v.setPadding(ins.getSystemWindowInsetLeft(),ins.getSystemWindowInsetTop(),ins.getSystemWindowInsetRight(),ins.getSystemWindowInsetBottom());return ins;
            });
            content=new FrameLayout(this);root.addView(content,new LinearLayout.LayoutParams(-1,0,1));
            LinearLayout bar=new LinearLayout(this);bar.setGravity(Gravity.CENTER);bar.setPadding(dp(16),0,dp(16),0);
            label=new TextView(this);label.setGravity(Gravity.CENTER);label.setTextColor(Color.WHITE);label.setTextSize(16);
            bar.addView(nav(-1),dp(48),dp(44));bar.addView(label,new LinearLayout.LayoutParams(0,-2,1));bar.addView(nav(1),dp(48),dp(44));
            root.addView(bar,-1,dp(76));setContentView(root);show(0);
        }catch(Exception e){throw new IllegalStateException(e);}
    }
    Button nav(int step){
        Button b=new Button(this);b.setText(step<0?"‹":"›");b.setTextSize(26);b.setTextColor(Color.WHITE);b.setPadding(0,0,0,0);
        GradientDrawable shape=new GradientDrawable();shape.setCornerRadius(dp(12));shape.setColor(0xff754dea);
        b.setBackground(shape);b.setOnClickListener(v->show(step));return b;
    }
    void show(int step){
        index=(index+items.length()+step)%items.length();
        try{
            JSONObject item=items.getJSONObject(index);
            String file=item.getString("file");
            label.setText(item.getString("name")+"    ·    "+(index+1)+" / "+items.length());
            content.removeAllViews();
            if(file.endsWith(".mesh")){
                GLSurfaceView gl=new GLSurfaceView(this);gl.setEGLContextClientVersion(3);
                Renderer model=new Renderer(read(file));gl.setRenderer(model);gl.setRenderMode(GLSurfaceView.RENDERMODE_WHEN_DIRTY);
                gl.setOnTouchListener((v,e)->{model.drag(e);gl.requestRender();return true;});content.addView(gl,-1,-1);
            }else{
                ImageView image=new ImageView(this);image.setScaleType(ImageView.ScaleType.FIT_CENTER);
                try(InputStream in=getAssets().open(file)){image.setImageBitmap(BitmapFactory.decodeStream(in));}
                content.addView(image,-1,-1);
            }
        }catch(Exception e){label.setText(e.getMessage());}
    }
    // FORGE_COMBAT
    static final class Renderer implements GLSurfaceView.Renderer{
        ByteBuffer vertices,indices;int count,program,offset;
        boolean duel;float lastX,lastY;
        volatile float pitch=12,yaw=-28;
        float[] projection=new float[16],model=new float[16],mvp=new float[16];
        Renderer(byte[] data){
            ByteBuffer buf=ByteBuffer.allocateDirect(data.length).order(ByteOrder.LITTLE_ENDIAN);
            buf.put(data).rewind();int n=buf.getInt();count=buf.getInt();offset=n*36;
            vertices=buf.slice().order(ByteOrder.nativeOrder());buf.position(8+offset);indices=buf.slice().order(ByteOrder.nativeOrder());
        }
        void drag(MotionEvent ev){
            float x=ev.getX(),y=ev.getY();
            if(ev.getAction()==MotionEvent.ACTION_MOVE){yaw+=(x-lastX)*.22f;pitch+=(y-lastY)*.22f;}
            lastX=x;lastY=y;
        }
        int shader(int kind,String source){
            int id=glCreateShader(kind);glShaderSource(id,source);glCompileShader(id);return id;
        }
        public void onSurfaceCreated(GL10 unused,EGLConfig config){
            if(duel)glClearColor(0,0,0,0);else glClearColor(.1f,.11f,.17f,1);glEnable(GL_DEPTH_TEST);
            program=glCreateProgram();
            glAttachShader(program,shader(GL_VERTEX_SHADER,"#version 300 es\nlayout(location=0) in vec3 p;layout(location=1) in vec3 n;layout(location=2) in vec3 c;uniform mat4 M,V;out vec3 normal;out vec3 color;void main(){gl_Position=V*vec4(p,1.);normal=mat3(M)*n;color=c;}"));
            glAttachShader(program,shader(GL_FRAGMENT_SHADER,"#version 300 es\nprecision highp float;in vec3 normal,color;out vec4 outColor;void main(){vec3 n=normalize(normal);vec3 l=normalize(vec3(-.6,1.,.8));float d=max(dot(l,n),0.);float spec=pow(max(0.,dot(n,normalize(l+vec3(0,0,1)))),45.);outColor=vec4(color*(.56+.54*d)+.28*spec,1.);}"));
            glLinkProgram(program);glUseProgram(program);
            int[] buffers=new int[2];glGenBuffers(2,buffers,0);
            glBindBuffer(GL_ARRAY_BUFFER,buffers[0]);glBufferData(GL_ARRAY_BUFFER,offset,vertices,GL_STATIC_DRAW);
            glBindBuffer(GL_ELEMENT_ARRAY_BUFFER,buffers[1]);glBufferData(GL_ELEMENT_ARRAY_BUFFER,count*4,indices,GL_STATIC_DRAW);
            for(int i=0;i<3;i++){glEnableVertexAttribArray(i);glVertexAttribPointer(i,3,GL_FLOAT,false,36,i*12);}
        }
        public void onSurfaceChanged(GL10 unused,int w,int h){
            glViewport(0,0,w,h);float a=(float)w/Math.max(1,h);
            float x=1.21f*Math.max(1,a),y=1.21f*Math.max(1,1/a);
            Matrix.orthoM(projection,0,-x,x,-y,y,-4,4);
        }
        public void onDrawFrame(GL10 unused){
            glClear(GL_COLOR_BUFFER_BIT|GL_DEPTH_BUFFER_BIT);
            Matrix.setRotateM(model,0,pitch,1,0,0);Matrix.rotateM(model,0,yaw,0,1,0);
            Matrix.multiplyMM(mvp,0,projection,0,model,0);
            glUniformMatrix4fv(glGetUniformLocation(program,"M"),1,false,model,0);
            glUniformMatrix4fv(glGetUniformLocation(program,"V"),1,false,mvp,0);
            glDrawElements(GL_TRIANGLES,count,GL_UNSIGNED_INT,0);
        }
    }
}
