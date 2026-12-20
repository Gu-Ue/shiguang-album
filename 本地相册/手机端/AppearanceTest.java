package org.shiguang.album;

public class AppearanceTest {
 static int count;
 static void check(boolean ok){if(!ok)throw new AssertionError("appearance "+count);count++;}
 public static void main(String[] args){
  check(Appearance.read(null)==Appearance.SYSTEM);
  check(Appearance.read("unknown")==Appearance.SYSTEM);
  for(boolean systemDark:new boolean[]{false,true}){
   check(Appearance.read("light").dark(systemDark)==false);
   check(Appearance.read("dark").dark(systemDark)==true);
   check(Appearance.read("system").dark(systemDark)==systemDark);
   for(Appearance a:Appearance.values()){
    check(Appearance.read(a.key)==a);
    check((a.dark(systemDark)!=a.dark(!systemDark))==(a==Appearance.SYSTEM));
   }
  }
  System.out.println(count+" appearance assertions passed");
 }
}
