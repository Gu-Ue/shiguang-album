package org.shiguang.album;

import android.app.Dialog;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.text.*;
import android.view.*;
import android.widget.*;
import org.json.*;
import java.util.*;

/** A paired phone receives a scoped conversation. Keys and tools stay on the PC. */
final class AlbumAssistant {
 final Main m;
 final String scope;
 final ArrayList<String> ids;
 final Map<String,Vault.Item> library=new HashMap<>();
 final Dialog dialog;
 final LinearLayout body,feed,controls;
 final ScrollView scroller;
 final EditText input;
 final TextView status,send,local,stop;
 final String draftKey;
 String sid="",ideaCode="";
 static void card(Main m,LinearLayout parent){
  try{
   JSONObject idea=new JSONObject(m.vault.pref.getString("assistant.idea",""));
   LinearLayout row=m.row(false);
   m.add(row,m.button("本机建议 · "+idea.getString("title"),false,()->{
    AlbumAssistant a=new AlbumAssistant(m,"idea",new ArrayList<>());
    a.ideaCode=idea.optString("code");a.show();
   }),0,-2,1,2);
   row.addView(m.button("忽略",false,()->{
    m.vault.pref.edit().putString("assistant.ignore",idea.optString("code")).remove("assistant.idea").apply();
    row.setVisibility(View.GONE);
   }));
   parent.addView(row);
  }catch(JSONException ignored){}
 }
 JSONObject current;
 boolean busy,waiting;
 int sequence;
 boolean opening,keepDraft;
 int offset;

 static void open(Main m,String kind){
  ArrayList<String> list=new ArrayList<>();
  if(!kind.equals("all")&&!kind.equals("resume")){
   for(Vault.Item x:m.shown)if(!x.video&&(!kind.equals("selected")||m.selection.has(x.tag)))list.add(x.id);
   if(list.isEmpty()){m.toast("请选择照片");return;}
  }
  new AlbumAssistant(m,kind,list).show();
 }
 AlbumAssistant(Main owner,String kind,ArrayList<String> list){
  m=owner;scope=kind;ids=list;
  for(Vault.Item x:m.vault.list)library.put(x.id,x);
  draftKey="assistant.draft."+kind+"."+list.hashCode();
  dialog=new Dialog(m,m.albumTheme());
  dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
  body=m.row(true);body.setBackgroundColor(m.bg);m.pad(body,12,9);
  m.subHeader(body,dialog,"AI 助手");
  controls=m.row(false);
  HorizontalScrollView rail=new HorizontalScrollView(m);rail.addView(controls);body.addView(rail);
  action("新对话",()->request(obj("action","new","kind","all")));
  action("历史",this::history);
  action("重新连接",this::connect);
  status=m.text("",13,m.muted,false);m.pad(status,4,6);body.addView(status);
  status.setBackground(m.fill(m.pale,14));status.setTextColor(m.green);m.pad(status,10,7);
  feed=m.row(true);feed.setGravity(Gravity.TOP);m.pad(feed,2,6);
  scroller=new ScrollView(m);scroller.addView(feed);m.add(body,scroller,-1,0,1,0);
  input=new EditText(m);m.styleInput(input,"问助手，或输入选片条件");
  input.setFilters(new InputFilter[]{new InputFilter.LengthFilter(1000)});
  input.setText(m.vault.pref.getString(draftKey,""));input.setBackground(m.fill(m.surface,20));
  m.pad(input,15,11);input.setMaxLines(3);m.add(body,input,-1,-2,0,3);
  LinearLayout bottom=m.row(false);body.addView(bottom);
  send=m.button("发送",true,()->ask(true));
  local=m.button("本机选片",false,()->ask(false));
  stop=m.button("停止",false,this::cancel);
  for(TextView v:new TextView[]{send,local,stop}){m.pad(v,2,6);m.add(bottom,v,0,m.dp(46),1,3);}
  input.setImeOptions(android.view.inputmethod.EditorInfo.IME_ACTION_SEND);
  input.setOnEditorActionListener((v,a,e)->{if(a==android.view.inputmethod.EditorInfo.IME_ACTION_SEND){ask(true);return true;}return false;});
  input.addTextChangedListener(new TextWatcher(){
   public void beforeTextChanged(CharSequence s,int start,int count,int after){}
   public void onTextChanged(CharSequence s,int start,int before,int count){}
   public void afterTextChanged(Editable s){m.vault.pref.edit().putString(draftKey,s.toString()).apply();}
  });
 }
 static JSONObject obj(Object... a){
  try{JSONObject b=new JSONObject();for(int i=0;i<a.length;i+=2)b.put((String)a[i],a[i+1]);return b;}
  catch(JSONException e){throw new IllegalArgumentException();}
 }
 void action(String label,Runnable r){m.add(controls,m.button(label,false,r),-2,-2,0,3);}
 void line(String label,boolean emph){
  TextView t=m.text(label,emph?16:14,emph?m.fg:m.muted,emph);m.pad(t,5,8);t.setTextIsSelectable(true);feed.addView(t);
 }
 void welcome(){
  LinearLayout hero=m.row(true);hero.setBackground(m.fill(m.surface,24));m.pad(hero,14,18);
  TextView mark=m.text("✦",25,m.green,true);mark.setGravity(Gravity.CENTER);hero.addView(mark);
  TextView title=m.text("想找哪段回忆？",21,m.fg,true);title.setGravity(Gravity.CENTER);hero.addView(title);
  TextView sub=m.text("点选一句话，修改后再发送",13,m.muted,false);
  sub.setGravity(Gravity.CENTER);m.pad(sub,0,8);hero.addView(sub);
  for(String s:new String[]{"找去年海边的日落，最多 12 张","优选照片","往年今日"}){
   TextView card=m.button(s,false,()->{input.setText(s);input.setSelection(s.length());input.requestFocus();});
   card.setGravity(Gravity.START|Gravity.CENTER_VERTICAL);m.pad(card,14,10);card.setBackground(m.fill(m.pale,16));
   m.add(hero,card,-1,-2,0,3);
  }
  feed.addView(hero);
 }
 void bubble(String text,boolean mine){
  LinearLayout outer=m.row(false);outer.setGravity(mine?Gravity.END:Gravity.START);m.pad(outer,3,6);
  TextView msg=m.text(text,15,mine?m.accentInk:m.fg,false);
  msg.setMaxWidth((int)(m.getResources().getDisplayMetrics().widthPixels*.78));
  msg.setTextIsSelectable(true);msg.setBackground(m.fill(mine?m.green:m.surface,18));
  m.pad(msg,14,11);outer.addView(msg);feed.addView(outer);
 }
 void show(){
  dialog.setContentView(body);
  dialog.setOnDismissListener(d->{if(busy||waiting)cancel();});
  dialog.show();Window win=dialog.getWindow();
  if(win!=null){win.setLayout(-1,-1);win.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);}
  welcome();
  line("在电脑「连接手机 → Wi-Fi 备份」开启助手权限，仅限同一局域网。",false);
  opening=!scope.equals("resume");connect();
 }
 void connect(){
  if(busy)return;
  if(!m.online){status.setText("电脑未连接 · 草稿已留在手机，不会自动发送");return;}
  request(obj("action","open"));
 }
 void enabled(boolean b){
  busy=!b;send.setEnabled(b&&!waiting);local.setEnabled(b&&!waiting);
  input.setEnabled(b&&!waiting);stop.setEnabled(!b||waiting);
  for(int i=0;i<controls.getChildCount();i++)controls.getChildAt(i).setEnabled(b&&!waiting);
 }
 void ask(boolean chat){
  String text=input.getText().toString().trim();
  if(text.isEmpty()||busy||waiting)return;
  if(sid.isEmpty()){m.toast("请先重新连接电脑");return;}
  request(obj("action","chat","offline",!chat,"text",text));
 }
 void cancel(){
  sequence++;waiting=false;enabled(true);
  status.setText("已停止 · 已发出的请求可能仍会计费");
  if(current!=null)render(current);
  new Thread(()->{try{new Wireless(m).send(m.vault.address(),"assistant",obj("action","stop"));}catch(Exception ignored){}}).start();
 }
 void request(JSONObject data){
  if(busy)return;
  String action=data.optString("action");
  try{data.put("sid",sid);}catch(Exception e){return;}
  int ticket=++sequence;
  offset=scroller.getScrollY();enabled(false);status.setText("正在等待电脑…");
  m.jobs.execute(()->{
   try{
    JSONObject result=new Wireless(m).send(m.vault.address(),"assistant",data);
    m.ui(()->{
     if(ticket!=sequence||!dialog.isShowing())return;
     waiting=false;enabled(true);
     if(result.has("error")){if(current!=null)render(current);status.setText(result.optString("error"));return;}
     JSONObject chat=result.optJSONObject("chat");
     if(chat==null){status.setText("请重新连接");return;}
     sid=chat.optString("sid");
     if(action.equals("open")||action.equals("ignore")){
      JSONArray ideas=result.optJSONArray("ideas");
      JSONObject first=ideas==null?null:ideas.optJSONObject(0);
      if(first!=null&&first.optString("code").equals(m.vault.pref.getString("assistant.ignore","")))first=null;
      m.vault.pref.edit().putString("assistant.idea",first==null?"":first.toString()).apply();
      m.deck.invalidatePage(1);
     }
     if(opening&&action.equals("open")){
      opening=false;keepDraft=true;
      if(scope.equals("idea")){request(obj("action","new","idea",ideaCode));return;}
      request(obj("action","new","kind",scope,"ids",new JSONArray(ids)));return;
     }
     if(result.has("review")){review(result);return;}
     if(action.equals("keep_results")||action.equals("chat")||action.equals("ask")||action.equals("approve"))input.setText("");
     if(action.equals("resume")||(action.equals("new")&&!keepDraft)||action.equals("erase"))input.setText(chat.optString("draft"));
     keepDraft=false;
     if(scope.equals("idea")&&action.equals("new")){
      m.vault.pref.edit().remove("assistant.idea").apply();m.deck.invalidatePage(1);
     }
     current=result;render(result);
     if(result.optJSONObject("books")!=null){
      synchronized(m.vault.pref){m.vault.pref.edit().putString("books.desktop",result.optJSONObject("books").toString()).apply();}
      m.deck.invalidatePage(1);
     }
     if(action.equals("omit"))scroller.post(()->scroller.scrollTo(0,offset));
    });
   }catch(Exception e){
    m.ui(()->{if(ticket==sequence&&dialog.isShowing()){
     waiting=false;enabled(true);
     if(current!=null)render(current);
     status.setText("未接通。检查同一 Wi-Fi、电脑助手授权和版本。草稿未补发。");
    }});
   }
  });
 }
 void history(){
  if(current==null)return;
  JSONArray sessions=current.optJSONArray("sessions");
  if(sessions==null)return;
  feed.removeAllViews();line("手机对话 · 仅保存在这台配对电脑",true);
  for(int i=0;i<sessions.length();i++){
   JSONObject item=sessions.optJSONObject(i);
   LinearLayout r=m.row(false);
   m.add(r,m.button(item.optString("name"),false,()->request(obj("action","resume","id",item.optString("sid")))),0,-2,1,2);
   r.addView(m.button("删除",false,()->new Prompt(m).setTitle("删除这段对话？").setMessage("已建相册和照片不变。")
    .setNegativeButton("取消",null).setPositiveButton("删除",(d,k)->request(obj("action","erase","id",item.optString("sid")))).show()));
   feed.addView(r);
  }
  feed.addView(m.button("返回对话",false,()->render(current)));
 }
 void review(JSONObject result){
  waiting=true;enabled(true);
  JSONObject r=result.optJSONObject("review"),c=result.optJSONObject("chat");
  feed.removeAllViews();
  status.setText("外发前核对 · "+r.optString("purpose"));
  line(r.optString("url")+"\n"+r.optString("model"),true);
  line("仅发送下面的文字，无图片。请检查是否含隐私信息。",false);
  if(r.optBoolean("hasResults")){
   line(r.optString("summary"),true);
   feed.addView(m.button("本机查看，不回传",false,()->request(obj("action","keep_results","ticket",r.optString("ticket")))));
  }
  line(r.optString("text"),false);
  line("服务商费用未知。按服务端保证的上限预留，单位人民币分。免费填 0。已预留 "+c.optInt("reserved")+" 分。",false);
  EditText budget=new EditText(m),cap=new EditText(m);
  m.styleInput(budget,"对话预算");m.styleInput(cap,"单次上限");
  for(EditText t:new EditText[]{budget,cap}){t.setInputType(android.text.InputType.TYPE_CLASS_NUMBER);feed.addView(t);}
  if(!c.isNull("budget")){budget.setText(c.optString("budget"));budget.setEnabled(false);}
  feed.addView(m.button("确认仅发送这一次",true,()->{
   try{request(obj("action","approve","ticket",r.optString("ticket"),"agree",true,
       "budget",Integer.parseInt(budget.getText().toString()),"cap",Integer.parseInt(cap.getText().toString())));}
   catch(Exception e){m.toast("请核对费用上限");}
  }));
  feed.addView(m.button("取消",false,this::cancel));scroller.scrollTo(0,0);
 }
 void render(JSONObject result){
  JSONObject c=result.optJSONObject("chat");
  if(c==null)return;
  feed.removeAllViews();
  status.setText(c.optString("label")+" · "+result.optString("model")+" "+result.optString("endpoint"));
  JSONArray turns=c.optJSONArray("turns"),photos=c.optJSONArray("rows"),removed=c.optJSONArray("omitted");
  if(turns.length()==0)welcome();
  for(int i=0;i<turns.length();i++){
   JSONObject t=turns.optJSONObject(i);
   bubble(t.optString("text"),true);
   JSONArray tools=t.optJSONArray("tools");
   StringBuilder caption=new StringBuilder("✦  时光助手");
   if(tools!=null)for(int j=0;j<tools.length();j++)caption.append("  ·  ").append(tools.optString(j));
   TextView meta=m.text(caption.toString(),12,m.green,true);m.pad(meta,5,3);feed.addView(meta);
   bubble(t.optString("reply"),false);
   if(!t.optString("delta").isEmpty())line(t.optString("delta"),false);
  }
  if(turns.length()>0){
   View last=feed.getChildAt(Math.max(0,feed.getChildCount()-3));
   scroller.post(()->{if(current==result)scroller.scrollTo(0,last.getTop());});
  }
  if(photos.length()==0)return;
  line(result.optString("conditions"),true);
  boolean saved=!c.optString("saved").isEmpty();
  List<String> omit=new ArrayList<>(),picked=new ArrayList<>();
  for(int i=0;i<removed.length();i++)omit.add(removed.optString(i));
  int missing=0;
  for(int i=0;i<photos.length();i++){
   JSONObject p=photos.optJSONObject(i);String id=p.optString("id");
   Vault.Item photo=library.get(id);
   if(photo==null||!photo.key().equals(photo.tag+"-"+p.optString("version"))){missing++;continue;}
   if(!omit.contains(id))picked.add(id);
   LinearLayout row=m.row(false);
   row.setBackground(m.fill(m.surface,16));m.pad(row,4,6);
   ImageView preview=new ImageView(m);preview.setScaleType(ImageView.ScaleType.CENTER_CROP);
   preview.setBackground(m.fill(m.pale,12));preview.setClipToOutline(true);
   m.add(row,preview,m.dp(92),m.dp(76),0,4);
   m.requestPreview(photo,true,()->dialog.isShowing()&&result==current,preview::setImageBitmap);
   Runnable showPhoto=()->{
    Dialog large=new Dialog(m,m.albumTheme());
    ImageView image=new ImageView(m);image.setBackgroundColor(Color.BLACK);
    image.setImageDrawable(preview.getDrawable());
    m.requestPreview(photo,true,()->large.isShowing(),image::setImageBitmap);image.setOnClickListener(e->large.dismiss());
    large.setContentView(image);large.show();large.getWindow().setLayout(-1,-1);
   };
   preview.setOnClickListener(v->showPhoto.run());
   if(id.equals(result.optString("focus")))preview.post(()->{if(dialog.isShowing()&&current==result)showPhoto.run();});
   String label=p.optString("reason")+(omit.contains(id)?" · 未选":" · 已选");
   TextView toggle=m.button(label,false,()->{
    List<String> next=new ArrayList<>(omit);if(!next.remove(id))next.add(id);
    request(obj("action","omit","title",c.optString("title"),"ids",new JSONArray(next)));
   });
   toggle.setEnabled(!saved);m.add(row,toggle,0,-2,1,2);
   if(!saved)row.addView(m.button("排除",false,()->request(obj("action","exclude","id",id))));
   m.add(feed,row,-1,-2,0,3);
  }
  if(missing>0){line("部分预览已变化，请更新预览后再核对。",false);return;}
  if(saved){line("已建相册 · "+c.optString("saved"),true);return;}
  if(!result.optBoolean("writable"))line("成册需电脑另行允许手机同步虚拟相册。",false);
  if(!picked.isEmpty())feed.addView(m.button("核对成册 · "+picked.size()+" 张",true,()->{
   EditText name=new EditText(m);m.styleInput(name,"相册名称");name.setText(c.optString("title"));
   new Prompt(m).setTitle("确认成册").setMessage("仅将已选的 "+picked.size()+" 张加入电脑虚拟相册，保留原件。")
   .setView(name).setNegativeButton("取消",null).setPositiveButton("确认成册",(d,i)->request(obj(
       "action","confirm","ids",new JSONArray(picked),"title",name.getText().toString()))).show();
  }));
 }
}
