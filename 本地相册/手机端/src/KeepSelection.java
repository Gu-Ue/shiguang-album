package org.shiguang.album;
import java.util.*;
/** Session state only. No file or MediaStore access. */
final class KeepSelection {
 private final LinkedHashSet<String> selected=new LinkedHashSet<>();
 boolean active;
 void begin(){selected.clear();active=true;}
 void end(){active=false;selected.clear();}
 boolean has(String tag){return selected.contains(tag);}
 void toggle(String tag){if(active&&!selected.add(tag))selected.remove(tag);}
 int count(){return selected.size();}
 void all(Collection<String> visible){
  if(!active)return;
  if(selected.containsAll(visible))selected.clear();
  else{selected.clear();selected.addAll(visible);}
 }
 List<String> changes(Set<String> kept,boolean add){
  List<String> out=new ArrayList<>();
  if(active)for(String tag:selected)if(kept.contains(tag)!=add)out.add(tag);
  return out;
 }
}
