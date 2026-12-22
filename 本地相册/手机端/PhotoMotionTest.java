package org.shiguang.album;

public class PhotoMotionTest {
 static int n;
 static void check(boolean ok){n++;if(!ok)throw new AssertionError(n);}
 static void near(float a,float b){check(Math.abs(a-b)<.001f);}
 public static void main(String[] args){
  PhotoMotion m=new PhotoMotion();
  m.beginTwist(0,120);m.twist(30,120);check(m.quarterTurn(42)==0);
  m.twist(89,112);check(m.quarterTurn(42)==1);
  m.beginTwist(-170,120);m.twist(113,110);check(m.quarterTurn(42)==-1);
  m.beginTwist(0,120);m.twist(4,72);m.twist(82,120);check(m.quarterTurn(42)==0);
  m.beginTwist(0,20);m.twist(90,20);check(m.quarterTurn(42)==0);
  m.beginTwist(0,120);m.twist(22,100);m.twist(43,72);check(m.quarterTurn(28)==1);
  m.beginTwist(0,120);m.twist(-40,165);check(m.quarterTurn(28)==-1);
  m.beginTwist(0,120);m.twist(166,120);check(m.quarterTurn(28)==2);
  m.beginTwist(0,120);m.twist(47,110);m.twist(7,120);check(m.quarterTurn(28)==0);
  m.begin(120,50,-20);m.pinch(240,64,-30);
  near(m.scale,2);near(m.x,-36);near(m.y,10);
  m.pinch(120,50,-20);near(m.scale,1);near(m.x,0);near(m.y,0);
  m.pinch(112,50,-20);check(!m.dismiss(false));check(m.reveal()>0);
  m.pinch(84,50,-20);check(m.dismiss(false));check(!m.dismiss(true));
  m.pinch(135,50,-20);check(!m.dismiss(false));near(m.reveal(),0);
  m.reset();m.scale=2;m.begin(200,0,0);m.pinch(70,0,0);
  check(!m.dismiss(false));m.pinch(60,0,0);check(m.dismiss(false));
  m.reset();m.begin(0,0,0);m.pinch(10,0,0);near(m.scale,1);
  m.pinch(1000,0,0);near(m.scale,12);m.pinch(0,0,0);near(m.scale,PhotoMotion.MIN);
  for(int i=1;i<=2000;i++){
   m.reset();m.begin(100,10,20);m.pinch(i,10,20);
   m.constrain(320,640,320,180);
   check(Float.isFinite(m.scale)&&m.scale>=PhotoMotion.MIN&&m.scale<=PhotoMotion.MAX);
   check(m.reveal()>=0&&m.reveal()<=1);
   if(m.scale>=1){
    check(Math.abs(m.x)<=160*(m.scale-1)+.001f);
    check(Math.abs(m.y)<=Math.max(0,(180*m.scale-640)*.5f));
   }
  }
  System.out.println("PhotoMotion passed "+n+" checks");
 }
}
