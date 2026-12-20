package org.shiguang.album;

import java.util.Arrays;

/** Pinch distances are relative to the same two fingertips for the whole gesture. */
final class GridScale {
 static final int[] STEPS={1,2,3,4,5,6,8,10,12,16,20};
 private GridScale(){}
 static int restore(int saved){return Arrays.binarySearch(STEPS,saved)>=0?saved:3;}
 static boolean compact(int count){return count>=8;}
 static int precision(int count){return count>=16?4:compact(count)?7:10;}
 static String title(int count){
  return count+" 列"+(count>=16?"  ·  年度总览":compact(count)?"  ·  月度总览":"");
 }
 static int choose(int initial,int current,float from,float span){
  if(from<=0||span<=0||!Float.isFinite(span)||!Float.isFinite(from))return current;
  int i=Arrays.binarySearch(STEPS,current);
  if(i<0)return restore(initial);
  double target=initial*(double)from/span;
  // A dead band on either side of a step prevents toggling when fingers tremble.
  while(i+1<STEPS.length&&target>Math.sqrt(STEPS[i]*STEPS[i+1])*1.037)i++;
  while(i>0&&target<Math.sqrt(STEPS[i]*STEPS[i-1])*.963)i--;
  return STEPS[i];
 }
 static int cell(int width,int gap,int count){
  return Math.max(1,(width-(count-1)*gap)/count);
 }
}
