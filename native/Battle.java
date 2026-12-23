    JSONObject duel,rules;
    JSONArray rows,actors;
    int cursor,hp,displayed=-1;
    TextView stats,info,title;
    LinearLayout arena;
    Button[] skills=new Button[3];
    TextView text(int size,int color) {
        TextView t=new TextView(this);
        t.setTextColor(color);t.setGravity(Gravity.CENTER);t.setTextSize(size);
        return t;
    }
    void launchBattle()throws Exception{
        duel=new JSONObject(new String(read("battle.json"),"UTF-8"));
        rules=duel.getJSONObject("rules");rows=duel.getJSONArray("rows");actors=duel.getJSONArray("actors");
        FrameLayout root=new FrameLayout(this);
        ImageView sky=new ImageView(this);
        sky.setScaleType(ImageView.ScaleType.CENTER_CROP);
        try(InputStream in=getAssets().open("arena.png")){sky.setImageBitmap(BitmapFactory.decodeStream(in));}
        root.addView(sky,-1,-1);
        LinearLayout column=new LinearLayout(this);
        column.setOrientation(LinearLayout.VERTICAL);
        column.setBackgroundColor(0x66111325);column.setPadding(dp(12),dp(45),dp(12),dp(38));
        root.addView(column,-1,-1);
        title=text(21,Color.WHITE);stats=text(15,0xffc9eafb);info=text(15,Color.WHITE);
        column.addView(title,-1,dp(60));column.addView(stats,-1,dp(95));
        arena=new LinearLayout(this);
        arena.setGravity(Gravity.CENTER);
        column.addView(arena,new LinearLayout.LayoutParams(-1,0,1));
        column.addView(info,-1,dp(78));
        LinearLayout deck=new LinearLayout(this);
        for(int i=0;i<3;i++){
            final int slot=i;
            Button b=new Button(this);skills[i]=b;
            b.setTextSize(13);b.setTextColor(Color.WHITE);
            GradientDrawable shape=new GradientDrawable();shape.setCornerRadius(dp(14));shape.setColor(0xee1b2037);
            shape.setStroke(dp(1),new int[]{0xff52ddff,0xff7de9ab,0xffc1a2fe}[i]);b.setBackground(shape);
            b.setOnClickListener(view->{try{strike(slot);}catch(Exception ex){throw new IllegalStateException(ex);}});
            LinearLayout.LayoutParams params=new LinearLayout.LayoutParams(0,dp(96),1);
            params.setMargins(dp(3),0,dp(3),0);deck.addView(b,params);
        }
        column.addView(deck,-1,dp(100));setContentView(root);
        hp=rules.getInt("hp");refresh("选择技能，击破所有敌人");
    }
    void refresh(String report)throws Exception{
        JSONArray now=rows.getJSONArray(cursor);
        int wave=now.getInt(3),outcome=hp<=0?-1:now.getInt(6);
        if(displayed!=wave){
            arena.removeAllViews();
            for(int i=0;i<2;i++){
                String filename=actors.getString(i==0?0:wave+1);
                if(!filename.endsWith(".mesh")){
                    ImageView picture=new ImageView(this);picture.setScaleType(ImageView.ScaleType.FIT_CENTER);
                    try(InputStream in=getAssets().open(filename)){picture.setImageBitmap(BitmapFactory.decodeStream(in));}
                    arena.addView(picture,new LinearLayout.LayoutParams(0,-1,1));continue;
                }
                GLSurfaceView view=new GLSurfaceView(this);view.setEGLContextClientVersion(3);
                view.setZOrderOnTop(true);view.setEGLConfigChooser(8,8,8,8,16,0);
                view.getHolder().setFormat(android.graphics.PixelFormat.TRANSLUCENT);
                Renderer unit=new Renderer(read(actors.getString(i==0?0:wave+1)));
                unit.duel=true;unit.yaw=i==0?45:-45;
                view.setRenderer(unit);view.setRenderMode(GLSurfaceView.RENDERMODE_WHEN_DIRTY);
                arena.addView(view,new LinearLayout.LayoutParams(0,-1,1));
            }
            displayed=wave;
        }
        JSONArray waves=rules.getJSONArray("waves");
        title.setText(rules.getString("title"));
        stats.setText("第 "+(wave+1)+" / "+waves.length()+" 波     ·     回合 "+now.getInt(4)+" / "+rules.getInt("turns")+"\n\n"+
            rules.getString("hero")+"   "+Math.max(0,hp)+" HP       "+waves.getJSONObject(wave).getString("name")+"   "+now.getInt(1)+" HP");
        info.setText(report+"\n"+(outcome==0?("能量 "+now.getInt(2)+" / 5   ·   敌方下击 "+now.getInt(5)):(outcome==1?"战斗胜利":"防线失守")));
        for(int i=0;i<3;i++){
            JSONObject skill=rules.getJSONArray("skills").getJSONObject(i);
            Button b=skills[i];boolean ready=outcome!=0||now.getInt(7+i)>=0;
            b.setEnabled(ready);b.setAlpha(ready?1f:0.45f);b.setVisibility(outcome!=0&&i!=1?View.GONE:View.VISIBLE);
            b.setText(outcome!=0?"再战一局":skill.getString("name")+"\n伤"+skill.getInt("damage")+" 防"+skill.getInt("guard")+" 疗"+skill.getInt("heal")+"\n能量 "+(skill.getInt("energy")>=0?"+":"")+skill.getInt("energy"));
        }
    }
    void strike(int slot)throws Exception{
        JSONArray old=rows.getJSONArray(cursor);
        if(hp<=0||old.getInt(6)!=0){cursor=0;hp=rules.getInt("hp");refresh("选择技能，击破所有敌人");return;}
        int next=old.getInt(7+slot);
        if(next<0)return;
        JSONObject action=rules.getJSONArray("skills").getJSONObject(slot);
        JSONArray n=rows.getJSONArray(next);
        int loss=(old.getInt(3)!=n.getInt(3)||n.getInt(1)==0)?0:Math.max(0,old.getInt(5)-action.getInt("guard"));
        hp=Math.min(rules.getInt("hp"),hp+action.getInt("heal"))-loss;cursor=next;
        refresh(action.getString("name")+"   ·   伤害 "+Math.min(old.getInt(1),action.getInt("damage"))+"   承伤 "+loss);
    }
