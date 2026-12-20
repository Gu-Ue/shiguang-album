package org.shiguang.album;

// Stable keys are independent of labels, order and the current system palette.
enum Appearance {
 SYSTEM("system","跟随系统"), LIGHT("light","浅色"), DARK("dark","深色");
 final String key,label;
 Appearance(String key,String label){this.key=key;this.label=label;}
 static Appearance read(String key){
  for(Appearance value:values())if(value.key.equals(key))return value;
  return SYSTEM;
 }
 boolean dark(boolean systemDark){return this==SYSTEM?systemDark:this==DARK;}
}
