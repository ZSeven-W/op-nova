extends SceneTree

func _initialize():
    bench.call_deferred()

func bench():
    RenderingServer.render_loop_enabled = false
    root.content_scale_size = Vector2i(1280,720)
    root.content_scale_mode = Window.CONTENT_SCALE_MODE_VIEWPORT
    root.disable_3d = true
    root.msaa_2d = Viewport.MSAA_4X
    print("Metal test MSAA=",root.msaa_2d)
    if root.msaa_2d != Viewport.MSAA_4X:
        quit(4)
        return
    var out := OS.get_environment("NOVA_BENCH_OUT")
    var frames := int(OS.get_environment("NOVA_BENCH_FRAMES"))
    if not frames: frames = 600
    var rid := RenderingServer.canvas_item_create()
    RenderingServer.canvas_item_set_parent(rid,root.world_2d.canvas)
    var colors := [Color("61e5d1"),Color("a798ff"),Color("ffae61"),Color("fafafc")]
    var csv := "frame,update_us,draw_us,total_us\n"
    var images := {}
    var begin := 0
    for t in range(frames+60):
        if t == 60: begin = int(Time.get_unix_time_from_system()*1000000)
        var start := Time.get_ticks_usec()
        RenderingServer.canvas_item_clear(rid)
        RenderingServer.canvas_item_add_rect(rid,Rect2(0,0,1280,720),Color("101323"))
        for band in range(4):
            for j in range(256):
                var id := band*256+j
                var x := (id*137+t*(1+band))%1264
                var y := (id*79+t*(1+(j%5)))%704
                RenderingServer.canvas_item_add_rect(rid,Rect2(x,y,6+band*2,6+band*2),colors[band])
        var update := Time.get_ticks_usec()-start
        RenderingServer.force_draw(false,1.0/60.0)
        var image := root.get_texture().get_image()
        var total := Time.get_ticks_usec()-start
        if image == null or image.get_size()!=Vector2i(1280,720):
            quit(3)
            return
        if t>=60:
            csv += "%d,%d,%d,%d\n" % [t-60,update,total-update,total]
            if t==60 or t==60+frames/2 or t==frames+59: images[t-60]=image
    var end := int(Time.get_unix_time_from_system()*1000000)
    FileAccess.open(out+".clock",FileAccess.WRITE).store_string("%d,%d" % [begin,end])
    FileAccess.open(out+".csv",FileAccess.WRITE).store_string(csv)
    for n in images: images[n].save_png(out+".%d.png" % n)
    RenderingServer.free_rid(rid)
    quit()
