//! 24-unit line icons for navigation, tools, menus and dialogs.
use eframe::egui::*;

fn gear_outline(center:Pos2,scale:f32)->Vec<Pos2>{
    let mut teeth=Vec::with_capacity(32);
    for i in 0..8{
        for (angle,radius) in [(-16.,7.9),(-9.,10.),(9.,10.),(16.,7.9)]{
            let a=(i as f32*45.+angle).to_radians();
            teeth.push(center+vec2(a.cos(),a.sin())*(scale*radius));
        }
    }
    teeth
}

#[test]
fn gear_teeth_are_concentric_and_mirrored(){
    for side in [16.,19.,21.,24.,26.25,32.]{
        let center=pos2(27.5,19.);
        let outline=gear_outline(center,side/24.);
        assert_eq!(outline.len(),32);
        for (i,p) in outline.iter().enumerate(){
            let a=*p-center;
            let b=outline[(i+8)%32]-center;
            assert!((b-vec2(-a.y,a.x)).length()<0.0001);
            let other=outline[(35-i)%32]-center;
            assert!((other-vec2(a.x,-a.y)).length()<0.0001);
        }
    }
}

pub fn draw(p:&Painter,c:Pos2,side:f32,ink:Color32,name:&str)->bool {
    let s=side/24.;
    let at=|x:f32,y:f32| c+vec2(x-12.,y-12.)*s;
    let stroke=Stroke::new((s*1.8).max(1.1),ink);
    let line=|xy:&[(f32,f32)]|{
        p.add(Shape::line(xy.iter().map(|&(x,y)|at(x,y)).collect(),stroke));
    };
    let ring=|x,y,r:f32|{p.circle_stroke(at(x,y),r*s,stroke);};
    let dot=|x,y,r:f32|{p.circle_filled(at(x,y),r*s,ink);};
    let frame=|l,t,r,b,round:f32|{
        p.rect_stroke(Rect::from_min_max(at(l,t),at(r,b)),round*s,stroke,StrokeKind::Middle);
    };
    let arc=|x:f32,y:f32,r:f32,a:f32,b:f32|{
        let points=(0..=14).map(|i| {
            let v=(a+(b-a)*i as f32/14.).to_radians();
            at(x+r*v.cos(),y+r*v.sin())
        }).collect();
        p.add(Shape::line(points,stroke));
    };
    let curve=|xy:[(f32,f32);4]|{
        p.add(epaint::CubicBezierShape::from_points_stroke(xy.map(|(x,y)|at(x,y)),false,Color32::TRANSPARENT,stroke));
    };
    match name{
        "全部照片"=>{frame(3.5,3.5,20.5,20.5,1.5);ring(15.8,8.9,1.5);
            line(&[(3.5,16.),(9.,10.5),(13.,14.5),(15.,12.5),(20.5,18.)]);}
        "我的相册"=>{frame(3.,8.,21.,21.,2.);line(&[(5.,5.),(19.,5.)]);line(&[(8.,2.),(16.,2.)]);}
        "个人收藏"|"已收藏"=>{
            let mut pts=Vec::with_capacity(36);
            for d in [-1.,1.]{
                let half=(0..=16).map(|i|{
                    let v=i as f32/16.;
                    let a=1.-v;
                    at(12.+d*(15.*a*a*v+42.*a*v*v+7.5*v*v*v),
                       6.5*a*a*a+3.*a*a*v+22.5*a*v*v+13.5*v*v*v)
                });
                if d<0.{pts.extend(half);pts.push(at(12.,20.6));}else{pts.extend(half.rev().take(16));}
            }
            silhouette(p,c,pts,stroke,name=="已收藏");
        }
        "视频"=>{frame(2.,6.,15.5,18.,2.);line(&[(15.5,10.),(22.,6.),(22.,18.),(15.5,14.)]);}
        "疑似证件"=>{frame(4.,10.,20.,21.,2.);arc(12.,7.,4.,180.,360.);
            for x in [8.,16.]{line(&[(x,7.),(x,10.)]);}line(&[(12.,14.),(12.,17.)]);}
        "人物"=>{ring(9.,8.,4.);arc(9.,20.5,7.,180.,360.);arc(15.6,8.3,3.55,-78.,76.);
            curve([(16.8,14.),(19.8,14.5),(21.8,17.),(21.8,20.)]);}
        "画面搜索"|"搜索"=>{ring(10.3,10.3,7.2);line(&[(15.5,15.5),(21.,21.)]);}
        "AI 助手"=>{for (x,y,r) in [(10.,12.,8.),(19.,5.,3.8)]{
            for a in [1.,-1.]{for b in [1.,-1.]{
                curve([(x,y+a*r),(x+b*r*0.14,y+a*r*0.26),(x+b*r*0.26,y+a*r*0.14),(x+b*r,y)]);
            }}
        }}
        "回收站"=>{line(&[(3.,6.),(21.,6.)]);line(&[(9.,6.),(9.,3.),(15.,3.),(15.,6.)]);
            line(&[(5.5,6.),(7.,21.),(17.,21.),(18.5,6.)]);for x in [10.,14.]{line(&[(x,10.),(x,17.)]);}}
        "重复与连拍"=>{
            frame(8.,5.,21.,19.,2.);
            for x in [2.,5.]{line(&[(x,7.),(x,17.)]);}
            line(&[(8.,15.),(12.,11.),(15.,14.),(17.,12.),(21.,16.)]);dot(17.,9.,1.1);
        }
        "精选回忆"=>{ring(12.,12.,9.);line(&[(12.,7.),(12.,13.),(16.,15.)]);}
        "资料库"=>{frame(3.,4.,7.,20.,1.);frame(9.,4.,13.,20.,1.);
            line(&[(15.,6.),(18.,5.),(22.,19.),(19.,20.),(15.,6.)]);}
        "复制"=>{frame(8.,8.,21.,21.,2.5);line(&[(4.,16.),(3.,16.),(3.,5.)]);arc(5.,5.,2.,180.,270.);line(&[(5.,3.),(16.,3.),(16.,4.)]);}
        "对比"=>{for x in [2.,14.]{frame(x,4.,x+8.,20.,1.8);}}
        "页面显示"=>{for x in [3.,14.]{for y in [3.,14.]{frame(x,y,x+7.,y+7.,1.6);}}}
        "标签"=>{line(&[(3.,4.),(12.,4.),(21.,13.),(13.,21.),(3.,11.),(3.,4.)]);ring(8.,8.5,1.35);}
        "标记"=>line(&[(6.,21.),(6.,3.),(18.,3.),(18.,21.),(12.,16.),(6.,21.)]),
        "评分"|"亮星"=>{
            let pts:Vec<_>=(0..10).map(|i|{
                let a=(i as f32*36.-90.).to_radians();let r=if i%2==0{10.}else{5.4};
                at(12.+r*a.cos(),12.5+r*a.sin())
            }).collect();
            silhouette(p,c,pts,stroke,name=="亮星");
        }
        "警告"=>{line(&[(12.,3.),(22.,20.),(2.,20.),(12.,3.)]);line(&[(12.,9.),(12.,13.)]);dot(12.,16.3,1.);}
        "人脸"=>{frame(3.,3.,21.,21.,4.);for x in [9.,15.]{dot(x,10.,1.);}
            curve([(8.,14.),(10.,17.),(14.,17.),(16.,14.)]);}
        "添加人物"=>{ring(9.,8.,4.);arc(9.,20.,7.,180.,360.);line(&[(16.,10.),(22.,10.)]);line(&[(19.,7.),(19.,13.)]);}
        "移出人物"=>{ring(9.,8.,4.);arc(9.,20.,7.,180.,360.);line(&[(16.,10.),(22.,10.)]);}
        "移动"=>{line(&[(3.,19.),(3.,5.),(10.,5.),(12.,8.),(21.,8.),(21.,10.)]);
            line(&[(3.,19.),(10.,19.)]);line(&[(11.,16.),(22.,16.)]);line(&[(18.,12.),(22.,16.),(18.,20.)]);}
        "独立播放"=>{line(&[(11.,4.),(4.,4.),(4.,20.),(20.,20.),(20.,13.)]);
            line(&[(11.,13.),(21.,3.)]);line(&[(14.,3.),(21.,3.),(21.,10.)]);}
        "放大查看"=>{
            line(&[(13.,4.),(20.,4.),(20.,11.)]);
            line(&[(20.,4.),(14.,10.)]);
            line(&[(4.,13.),(4.,20.),(11.,20.)]);
            line(&[(4.,20.),(10.,14.)]);
        }
        "全屏"|"退出全屏"=>{
            for d in [-1.,1.]{for e in [-1.,1.]{
                let (a,b)=if name=="全屏"{(9.,3.5)}else{(3.5,9.)};
                line(&[(12.+d*b,12.+e*a),(12.+d*a,12.+e*a),(12.+d*a,12.+e*b)]);
            }}
        }
        "音量"|"静音"=>{
            line(&[(3.,9.),(7.,9.),(12.,5.),(12.,19.),(7.,15.),(3.,15.),(3.,9.)]);
            if name=="静音"{line(&[(16.,9.5),(21.,14.5)]);line(&[(16.,14.5),(21.,9.5)]);}
            else{arc(12.,12.,5.,-42.,42.);arc(12.,12.,9.,-42.,42.);}
        }
        "下箭头"=>{line(&[(12.,3.),(12.,21.)]);line(&[(4.,13.),(12.,21.),(20.,13.)]);}
        "上箭头"=>{line(&[(12.,21.),(12.,3.)]);line(&[(4.,11.),(12.,3.),(20.,11.)]);}
        "右箭头"=>{line(&[(3.,12.),(21.,12.)]);line(&[(13.,4.),(21.,12.),(13.,20.)]);}
        "向左"=>line(&[(15.,5.),(8.,12.),(15.,19.)]),
        "向右"=>line(&[(9.,5.),(16.,12.),(9.,19.)]),
        "向下"=>line(&[(5.,9.),(12.,16.),(19.,9.)]),
        "向上"=>line(&[(5.,15.),(12.,8.),(19.,15.)]),
        "关闭"=>{line(&[(5.,5.),(19.,19.)]);line(&[(5.,19.),(19.,5.)]);}
        "无线"=>{for r in [5.,10.,14.]{arc(12.,20.,r,228.,312.);}dot(12.,20.,1.1);}
        "配对"=>{arc(8.,16.,4.,45.,225.);arc(16.,8.,4.,225.,405.);
            for d in [-1.,1.]{line(&[(8.+d*2.83,16.+d*2.83),(11.+d*2.83,13.+d*2.83)]);
                line(&[(13.+d*2.83,11.+d*2.83),(16.+d*2.83,8.+d*2.83)]);}
            line(&[(9.,15.),(15.,9.)]);}
        "电源"=>{arc(12.,12.5,9.,-55.,235.);line(&[(12.,2.),(12.,11.)]);}
        "数据线"=>{line(&[(8.,3.),(8.,8.)]);line(&[(16.,3.),(16.,8.)]);
            line(&[(5.,8.),(19.,8.),(19.,11.)]);arc(12.,11.,7.,0.,180.);line(&[(5.,8.),(5.,11.)]);line(&[(12.,18.),(12.,22.)]);}
        "U盘"=>{frame(5.,8.,19.,22.,2.);line(&[(8.,8.),(8.,2.),(16.,2.),(16.,8.)]);line(&[(10.,17.),(14.,17.)]);}
        "恢复"=>{arc(12.,12.,9.,-150.,137.);line(&[(3.,3.),(3.,9.),(9.,9.)]);line(&[(12.,7.),(12.,12.),(16.,14.)]);}
        "备份"=>{line(&[(12.,15.),(12.,3.)]);line(&[(7.,8.),(12.,3.),(17.,8.)]);line(&[(3.,15.),(3.,20.),(21.,20.),(21.,15.)]);}
        "保存"=>{line(&[(3.,3.),(17.,3.),(21.,7.),(21.,21.),(3.,21.),(3.,3.)]);
            line(&[(7.,3.),(7.,9.),(16.,9.),(16.,3.)]);line(&[(7.,21.),(7.,14.),(17.,14.),(17.,21.)]);}
        "日期修复"=>{frame(3.,5.,21.,21.,2.);line(&[(3.,10.),(21.,10.)]);
            for x in [8.,16.]{line(&[(x,3.),(x,7.)]);dot(x,15.,1.1);}}
        "连接手机"=>{frame(6.,2.,18.,22.,2.);line(&[(11.,18.5),(13.,18.5)]);}
        "相册管理"=>{
            ring(12.,12.,3.4);
            p.add(Shape::closed_line(gear_outline(c,s),stroke));
        }
        "使用教程"=>{ring(12.,12.,9.7);curve([(9.,9.),(9.,5.),(15.3,5.),(15.3,9.)]);
            curve([(15.3,9.),(15.3,11.7),(12.,11.4),(12.,14.3)]);dot(12.,17.4,1.05);}
        "返回"=>{line(&[(11.,5.),(4.,12.),(11.,19.)]);line(&[(4.,12.),(20.,12.)]);}
        "选择"=>{
            for (x,y,a) in [(5.,5.,180.),(19.,5.,270.),(19.,19.,0.),(5.,19.,90.)]{
                let dx=if x<12.{1.}else{-1.};
                let dy=if y<12.{1.}else{-1.};
                arc(x,y,2.,a,a+90.);
                line(&[(x-2.*dx,y),(x-2.*dx,y+3.*dy)]);
                line(&[(x,y-2.*dy),(x+3.*dx,y-2.*dy)]);
            }
            line(&[(7.,12.),(10.5,15.5),(17.,9.)]);
        }
        "文件夹"|"新建相册"=>{
            line(&[(3.,6.),(3.,18.)]);arc(5.,6.,2.,180.,270.);
            line(&[(5.,4.),(9.,4.),(11.,7.),(19.,7.)]);arc(19.,9.,2.,270.,360.);
            line(&[(21.,9.),(21.,18.)]);arc(19.,18.,2.,0.,90.);
            line(&[(19.,20.),(5.,20.)]);arc(5.,18.,2.,90.,180.);
            if name=="新建相册"{line(&[(9.,13.5),(15.,13.5)]);line(&[(12.,10.5),(12.,16.5)]);}
        }
        "新对话"=>{
            line(&[(17.,3.),(4.,16.),(3.,21.),(8.,20.),(21.,7.)]);
            curve([(17.,3.),(17.6,2.4),(18.4,2.4),(19.,3.)]);
            line(&[(19.,3.),(21.,5.)]);curve([(21.,5.),(21.6,5.6),(21.6,6.4),(21.,7.)]);
            line(&[(15.,5.),(19.,9.)]);line(&[(14.,21.),(21.,21.)]);
        }
        "新增连接"=>{line(&[(12.,4.),(12.,20.)]);line(&[(4.,12.),(20.,12.)]);}
        "完成"=>line(&[(4.,12.),(10.,18.),(20.,6.)]),
        "全选"|"取消全选"=>{
            frame(6.5,6.5,21.,21.,2.);line(&[(3.,16.),(3.,5.)]);arc(5.,5.,2.,180.,270.);
            line(&[(5.,3.),(16.,3.)]);
            if name=="全选"{line(&[(9.5,13.5),(12.5,16.5),(18.,11.)]);}
            else{line(&[(10.,13.8),(17.5,13.8)]);}
        }
        "整本导出"=>{
            line(&[(12.,3.),(12.,15.)]);line(&[(6.8,10.),(12.,15.2),(17.2,10.)]);
            line(&[(3.,15.),(3.,18.)]);arc(5.,18.,2.,90.,180.);
            line(&[(5.,20.),(19.,20.)]);arc(19.,18.,2.,0.,90.);line(&[(21.,18.),(21.,15.)]);
        }
        "文件详情"=>{ring(12.,12.,9.);dot(12.,8.,1.);line(&[(12.,11.5),(12.,16.)]);}
        "幻灯片"=>line(&[(7.,4.),(19.5,12.),(7.,20.),(7.,4.)]),
        "视图"=>{for (x,y) in [(8.,7.),(16.,17.)]{ring(x,y,2.5);line(&[(3.,y),(x-2.5,y)]);line(&[(x+2.5,y),(21.,y)]);}}
        "刷新"=>{
            arc(12.,12.,8.,198.,334.);line(&[(19.5,3.),(19.5,9.),(13.5,9.)]);
            arc(12.,12.,8.,18.,154.);line(&[(4.5,21.),(4.5,15.),(10.5,15.)]);
        }
        "更多"=>{for x in [5.,12.,19.]{dot(x,12.,1.55);}}
        "筛选"=>line(&[(2.,4.),(22.,4.),(14.,13.),(14.,20.),(10.,18.),(10.,13.),(2.,4.)]),
        _=>return false,
    }
    true
}


// One mesh avoids anti-aliased seams inside filled stars and hearts.
fn silhouette(p:&Painter,c:Pos2,pts:Vec<Pos2>,stroke:Stroke,filled:bool){
    if filled{
        let mut mesh=Mesh::default();
        mesh.colored_vertex(c,stroke.color);
        for &v in &pts{mesh.colored_vertex(v,stroke.color);}
        for i in 0..pts.len() as u32{mesh.add_triangle(0,i+1,(i+1)%pts.len() as u32+1);}
        p.add(Shape::mesh(mesh));
    }
    p.add(Shape::closed_line(pts,stroke));
}

pub fn caption(u:&Ui,text:&str,ink:Color32)->WidgetText{
    let mut job=eframe::egui::text::LayoutJob::default();
    job.append(text,22.,TextFormat::simple(TextStyle::Button.resolve(u.style()),ink));
    job.into()
}
pub fn close(u:&mut Ui,label:&str,side:f32)->Response{
    button(u,"关闭",label,Vec2::splat(side),18.,u.visuals().text_color())
}

pub fn page_button(u:&mut Ui,r:Rect,next:bool)->Response{
    let b=u.put(r,Button::new("").corner_radius(18));
    let name=if next{"下一项"}else{"上一项"};
    draw(u.painter(),b.rect.center(),20.,u.visuals().text_color(),if next{"向右"}else{"向左"});
    b.widget_info(||WidgetInfo::labeled(WidgetType::Button,b.enabled(),name));
    b.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(name)
}

pub fn inline(u:&mut Ui,name:&str,size:f32,ink:Color32){
    let (r,_)=u.allocate_exact_size(Vec2::splat(size),Sense::hover());
    let drawn=draw(u.painter(),r.center(),size,ink,name);
    debug_assert!(drawn,"unknown icon {name}");
}

pub fn button(u:&mut Ui,name:&str,tip:&str,hit:Vec2,size:f32,ink:Color32)->Response{
    let (r,b)=u.allocate_exact_size(hit,Sense::click());
    if b.hovered()||b.has_focus()||b.is_pointer_button_down_on(){
        u.painter().rect_filled(r,10,u.style().interact(&b).weak_bg_fill);
    }
    let drawn=draw(u.painter(),r.center(),size,ink,name);
    debug_assert!(drawn,"unknown icon {name}");
    b.widget_info(||WidgetInfo::labeled(WidgetType::Button,b.enabled(),tip));
    b.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip)
}

#[test]
fn rail_icons_have_vector_outlines() {
    let ctx=Context::default();
    let _=ctx.run(RawInput::default(),|c|{
        let p=c.debug_painter();
        for name in crate::NAV.iter().map(|item|item.1).chain([
            "重复与连拍","精选回忆","资料库","日期修复","文件夹","连接手机","相册管理","使用教程",
            "视图","搜索","更多","筛选","幻灯片","刷新","返回","选择","新建相册",
            "新对话","新增连接","完成","全选","取消全选","整本导出","文件详情",
            "移动","复制","对比","页面显示","评分","亮星","标签","标记","警告","人脸",
            "添加人物","移出人物","独立播放","全屏","退出全屏","音量","静音","已收藏",
            "上箭头","下箭头","右箭头","向右","向左","向上","向下","关闭","无线","配对",
            "电源","数据线","U盘","恢复","备份","保存"
        ]){
            assert!(draw(&p,pos2(20.,20.),20.,Color32::WHITE,name),"{name}");
        }
    });
}
