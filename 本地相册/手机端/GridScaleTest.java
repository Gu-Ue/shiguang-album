package org.shiguang.album;

public class GridScaleTest {
 static void check(boolean ok){if(!ok)throw new AssertionError();}
 public static void main(String[] args){
  check(GridScale.restore(7)==3&&GridScale.restore(20)==20);
  for(int c:GridScale.STEPS){
   check(GridScale.choose(c,c,200,200)==c);
   check(GridScale.choose(c,c,200,0)==c);
   for(int width:new int[]{262,320,352,412,600,1080,1440}){
    int gap=GridScale.compact(c)?1:2;
    check(GridScale.cell(width,gap,c)*c+(c-1)*gap<=width);
   }
  }
  int last=3;
  for(int d=252;d>=30;d--){int k=GridScale.choose(3,last,252,d);check(k>=last);last=k;}
  check(last==20);
  for(int d=30;d<=252;d++){int k=GridScale.choose(3,last,252,d);check(k<=last);last=k;}
  check(last==3);
  check(GridScale.choose(6,6,210,181)==6&&GridScale.choose(6,8,210,181)==8);
  check(GridScale.precision(6)==10&&GridScale.precision(8)==7&&GridScale.precision(20)==4);
  System.out.println("GridScale: 11 levels, round trip, width, threshold and grouping OK");
 }
}
