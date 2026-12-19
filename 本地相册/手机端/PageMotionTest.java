package org.shiguang.album;
public class PageMotionTest {
 static int cases;
 static void check(boolean ok){if(!ok)throw new AssertionError("case "+cases);cases++;}
 static void near(float a,float b){check(Math.abs(a-b)<.01f);}
 public static void main(String[] args){
  for(int density=1;density<=4;density++){
   int w=372*density,slop=8*density;
   for(int sign:new int[]{-1,1}){
    PageMotion p=new PageMotion();
    p.begin(0,0,true);
    check(!p.drag(sign*slop,0,slop,w,true,true));
    check(p.drag(sign*(slop+w*.15f),0,slop,w,true,true));
    near(p.offset,sign*w*.15f);
    check(p.destination(0,w,density,true,true)==0);
    check(p.destination(sign*900*density,w,density,true,true)==-sign);
    for(int i=16;i<=95;i++){
     p.drag(sign*(slop+w*i/100f),0,slop,w,true,true);
     near(p.offset,sign*w*i/100f);
     int dir=p.destination(0,w,density,true,true);
     if(i!=28)check(dir==(i>28?-sign:0));
     int ms=p.duration(-dir*w,0,w);
     check(ms>=95&&ms<=265);
    }
    check(p.destination(-sign*1000*density,w,density,true,true)==0);
    p.drag(sign*slop,0,slop,w,true,true);near(p.offset,0);
    p.reset();p.begin(0,0,true);
    p.drag(w*sign,0,slop,w,sign<0,sign>0);
    check(Math.abs(p.offset)<.16f*w);
    check(p.destination(sign*5000,w,density,sign<0,sign>0)==0);
    float edge=p.offset;
    p.begin(5,0,true);p.drag(5,0,slop,w,sign<0,sign>0);near(edge,p.offset);
    p.reset();p.begin(0,0,false);
    check(!p.drag(sign*w,0,slop,w,true,true));
    p.begin(0,0,true);
    check(!p.drag(sign*10,80,slop,w,true,true));
    check(!p.drag(sign*w,80,slop,w,true,true));
    p.reset();p.offset=w*.7f*sign;
    float old=p.offset-w*sign;
    p.offset=old;p.begin(50,0,true);p.drag(50+sign*15,0,slop,w,true,true);
    near(p.offset,old+sign*15);
   }
  }
  System.out.println(cases+" motion assertions passed");
 }
}
