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
 final LinearLayout body,feed,controls,compose,entry,actions;
 final TextView pageTitle;
 private int geometry=-1;
 final View actionGap;
 final ScrollView scroller;
 final EditText input;
 final TextView status,send,local,stop,cancelEdit;
 final String draftKey;
 String sid="",ideaCode="";
 // Only a text tool response for this conversation and endpoint may reuse the choice.
 private String consentScope="";
 private boolean forwardResults;
 private JSONObject deferredReview;
 static void card(Main m,LinearLayout parent){
  try{
   JSONObject idea=new JSONObject(m.vault.pref.getString("assistant.idea",""));
   LinearLayout row=m.row(false);
   m.add(row,m.button("本机建议    "+idea.getString("title"),false,()->{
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
  body=new LinearLayout(m){
   {setOrientation(VERTICAL);}
   @Override protected void onMeasure(int w,int h){
    int pad=Math.max(m.dp(12),(MeasureSpec.getSize(w)-m.dp(700))/2);
    fitComposer(MeasureSpec.getSize(w),MeasureSpec.getSize(h));
    int inset=m.assistantDock.inset(AlbumAssistant.this,MeasureSpec.getSize(w),MeasureSpec.getSize(h));
    setPadding(pad,0,pad,inset);
    super.onMeasure(w,h);
   }
  };
  m.pageSurface(body);body.setFocusableInTouchMode(true);
  controls=m.row(false);controls.setGravity(Gravity.CENTER_VERTICAL);m.headerBackground(controls);
  controls.setPadding(m.dp(16),m.dp(8),m.dp(16),0);
  LinearLayout.LayoutParams bar=new LinearLayout.LayoutParams(-1,-2);
  bar.setMargins(-m.dp(12),0,-m.dp(12),0);body.setClipToPadding(false);body.addView(controls,bar);
  TextView name=pageTitle=m.text("AI 助手",m.headerSize(),m.fg,true);name.setGravity(Gravity.START|Gravity.CENTER_VERTICAL);name.setMaxLines(1);
  m.add(controls,name,0,m.dp(46),1,0);
  TextView start=m.headerIcon("compose","新对话",()->{if(sid.isEmpty())connectionInfo();else request(obj("action","new","kind","all"));});
  m.add(controls,start,m.dp(44),m.dp(46),0,0);
  status=m.text("连接电脑",13,m.muted,false);status.setGravity(Gravity.CENTER);m.pad(status,4,5);
  status.setOnClickListener(v->connectionInfo());status.setMaxLines(2);status.setEllipsize(TextUtils.TruncateAt.END);
  body.addView(status,-1,-2);
  feed=m.row(true);feed.setGravity(Gravity.CENTER_VERTICAL);m.pad(feed,3,10);
  scroller=new AssistantDock.Conversation(this);scroller.setFillViewport(true);scroller.setVerticalScrollBarEnabled(false);
  scroller.addView(feed);m.add(body,scroller,-1,0,1,0);
  compose=m.row(true);m.pad(compose,10,8);
  android.graphics.drawable.GradientDrawable panel=Ui.panel(m,24);
  compose.setBackground(panel);
  body.addView(compose,-1,-2);
  cancelEdit=m.button("取消编辑",false,()->endEdit(true));
  cancelEdit.setTextSize(13);cancelEdit.setVisibility(View.GONE);
  m.add(compose,cancelEdit,-1,m.dp(36),0,0);
  entry=m.row(true);compose.addView(entry,-1,-2);
  input=new EditText(m);m.styleInput(input,"给时光助手发消息");
  input.setSingleLine(false);input.setHorizontallyScrolling(false);
  input.setFilters(new InputFilter[]{new InputFilter.LengthFilter(1000)});
  input.setText(m.vault.pref.getString(draftKey,""));input.setBackground(null);
  m.pad(input,8,9);input.setMinimumHeight(m.dp(46));input.setMaxLines(3);m.add(entry,input,-1,-2,0,0);
  LinearLayout bottom=actions=m.row(false);bottom.setGravity(Gravity.CENTER_VERTICAL);entry.addView(bottom,-1,-2);
  m.add(bottom,icon("示例指令","plus",this::examples),m.dp(40),m.dp(42),0,0);
  local=m.button("本机选片",false,()->ask(false));local.setTextSize(13);m.pad(local,11,6);
  local.setBackground(m.touchSurface(m.pale,18));local.setMaxLines(1);
  m.add(bottom,local,-2,-2,0,1);actionGap=new View(m);m.add(bottom,actionGap,0,1,1,0);
  send=icon("发送","send",()->ask(true));stop=icon("停止","stop",this::cancel);
  for(TextView v:new TextView[]{send,stop}){
   v.setBackground(m.touchSurface(m.fg,22));m.add(bottom,v,m.dp(48),m.dp(48),0,1);
  }
  stop.setVisibility(View.GONE);send.setAlpha(input.length()==0?.35f:1f);
  input.setImeOptions(android.view.inputmethod.EditorInfo.IME_ACTION_SEND|android.view.inputmethod.EditorInfo.IME_FLAG_NO_EXTRACT_UI);
  input.setOnEditorActionListener((v,a,e)->{if(a==android.view.inputmethod.EditorInfo.IME_ACTION_SEND){ask(true);return true;}return false;});
  input.addTextChangedListener(new TextWatcher(){
   public void beforeTextChanged(CharSequence s,int start,int count,int after){}
   public void onTextChanged(CharSequence s,int start,int before,int count){}
   public void afterTextChanged(Editable s){
    send.setAlpha(s.toString().trim().isEmpty()?.35f:1f);
    if(editing<0||outgoing!=null)m.vault.pref.edit().putString(draftKey,s.toString()).apply();
   }
  });
  welcome();
 }
 // Reflow the existing input, never detach it or restart the keyboard during rotation.
 private void fitComposer(int w,int h){
  boolean wide=m.compactWindow(w,h);
  boolean low=wide&&h<m.dp(260);
  boolean typing=low&&h<m.dp(220);
  int next=typing?3:low?2:wide?1:0;
  if(geometry==next)return;
  geometry=next;
  pageTitle.setTextSize(wide?20:23);
  pageTitle.setEllipsize(TextUtils.TruncateAt.END);
  pageTitle.setLayoutParams(new LinearLayout.LayoutParams(wide?-2:0,m.dp(46),wide?0:1));
  if(wide&&status.getParent()==body){
   body.removeView(status);controls.addView(status,1,new LinearLayout.LayoutParams(0,-2,1));
  }else if(!wide&&status.getParent()==controls){
   controls.removeView(status);body.addView(status,1,new LinearLayout.LayoutParams(-1,-2));
  }
  controls.setPadding(m.dp(16),m.dp(wide?0:8),m.dp(16),0);
  // Only the composer and conversation need to share the IME's remaining space.
  controls.setVisibility(typing?View.GONE:View.VISIBLE);
  status.setMaxLines(low?1:2);
  m.pad(compose,10,wide?3:8);
  entry.setOrientation(wide?LinearLayout.HORIZONTAL:LinearLayout.VERTICAL);
  input.setLayoutParams(new LinearLayout.LayoutParams(wide?0:-1,-2,wide?1:0));
  input.setMaxLines(low?1:wide?2:3);
  actionGap.setVisibility(wide?View.GONE:View.VISIBLE);
  actions.setLayoutParams(new LinearLayout.LayoutParams(wide?-2:-1,-2));
 }
 boolean activated;
 int editing=-1;
 String previousDraft="",outgoing;
 void edit(int index,String text){
  if(busy||waiting)return;
  if(editing<0)previousDraft=input.getText().toString();
  editing=index;
  cancelEdit.setText("重发将替换此处及后续回复    取消编辑");
  cancelEdit.setVisibility(View.VISIBLE);
  fill(text);
 }
 void endEdit(boolean restore){
  if(editing<0)return;
  editing=-1;
  cancelEdit.setVisibility(View.GONE);
  if(restore)input.setText(previousDraft);
  previousDraft="";
 }
 void finishQuestion(boolean success){
  if(outgoing==null)return;
  boolean empty=input.length()==0;
  if(success)endEdit(empty);
  else if(empty)input.setText(outgoing);
  else endEdit(false);
  outgoing=null;
  cancelEdit.setVisibility(editing<0?View.GONE:View.VISIBLE);
 }
 TextView partial;
 void poll(int generation,String ticket){
  m.handler.postDelayed(()->{
   if(!attached()||sequence!=generation||!busy||partial==null)return;
   if(!m.foreground){poll(generation,ticket);return;}
   JSONObject data=obj("action","stream_state","sid",sid,"ticket",ticket);
   m.media.execute(()->{
    try{
     JSONObject res=new Wireless(m).send(m.vault.address(),"assistant",data);
     String text=res.optString("partial");
     m.ui(()->{
      if(sequence!=generation||!busy||!attached()||partial==null)return;
      if(!text.isEmpty()&&!text.contentEquals(partial.getText())){
       boolean follow=!scroller.canScrollVertically(1);
       partial.setText(formatted(text));status.setText("正在生成…");
       if(follow)scroller.post(()->{if(generation==sequence)scroller.scrollTo(0,feed.getHeight());});
      }
      poll(generation,ticket);
     });
    }catch(Exception ignored){} // A failed progress read must never resend the question.
   });
  },220);
 }

 boolean attached(){return m.deck!=null&&m.deck.assistant==this;}
 void show(){m.deck.openAssistant(this);}
 void resumeTools(){if(deferredReview!=null){JSONObject r=deferredReview;deferredReview=null;toolPrompt(r);}}
 void activate(){
  if(deferredReview!=null){resumeTools();return;}
  if(activated){
   updateGrant();
   if(sid.isEmpty()&&!busy&&!waiting&&m.online)connect();
   return;
  }
  activated=true;opening=!scope.equals("resume");connect();
 }
 void connectionInfo(){
  if(busy||waiting)return;
  String model=current==null?"":current.optString("endpoint");
  new Prompt(m).setTitle("连接电脑").setMessage((model.isEmpty()?"":model+"\n文字直接发送，可能计费。30 分钟内有效。工具结果分享前会单独询问。\n\n")+"在电脑「连接手机 → Wi-Fi 备份」中允许本机使用助手。两端需处于同一局域网，密钥保留在电脑。")
   .setNegativeButton("关闭",null).setPositiveButton("重新连接",(d,k)->connect()).show();
 }
 void fill(String text){
  if(busy||waiting)return;
  input.setText(text);input.setSelection(input.length());input.requestFocus();
  input.post(()->m.getSystemService(android.view.inputmethod.InputMethodManager.class).showSoftInput(input,0));
 }
 void examples(){
  String[] examples={"找海边日落","只看去年","保留 12 张","人物列表","复核人物 人物1","合影 人物1 人物2","往年今日"};
  new Prompt(m).setTitle("试试这样问").setItems(examples,(d,k)->fill(examples[k])).show();
 }
 TextView icon(String label,String key,Runnable action){
  TextView v=new TextView(m){
   final android.graphics.Paint p=new android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG);
   @Override protected void onDraw(android.graphics.Canvas c){
    super.onDraw(c);
    float s=m.dp(key.equals("copy")||key.equals("edit")?17:22)/24f;
    c.save();c.translate(getWidth()/2f,getHeight()/2f);c.scale(s,s);c.translate(-12,-12);
    p.setColor(key.equals("send")||key.equals("stop")?m.bg:key.equals("copy")||key.equals("edit")?m.muted:m.fg);
    p.setStyle(android.graphics.Paint.Style.STROKE);p.setStrokeWidth(1.8f);
    p.setStrokeCap(android.graphics.Paint.Cap.ROUND);p.setStrokeJoin(android.graphics.Paint.Join.ROUND);
    switch(key){
     case "edit":
      c.rotate(45,14,9);c.drawRoundRect(12,1,16,16,1,1,p);c.drawLine(12,16,14,19,p);c.drawLine(16,16,14,19,p);break;
     case "copy":c.drawRoundRect(8,8,21,21,3,3,p);c.drawLine(4,15,4,6,p);c.drawArc(4,3,10,9,180,90,false,p);c.drawLine(7,3,15,3,p);break;
     case "plus":c.drawLine(4,12,20,12,p);c.drawLine(12,4,12,20,p);break;
     case "send":c.drawLine(12,20,12,4,p);c.drawLine(5,11,12,4,p);c.drawLine(19,11,12,4,p);break;
     case "stop":p.setStyle(android.graphics.Paint.Style.FILL);c.drawRoundRect(5,5,19,19,3,3,p);break;
    }
    c.restore();
   }
  };
  v.setContentDescription(label);v.setBackground(m.touchSurface(Color.TRANSPARENT,22));
  v.setOnClickListener(e->action.run());return v;
 }

 static JSONObject obj(Object... a){
  try{JSONObject b=new JSONObject();for(int i=0;i<a.length;i+=2)b.put((String)a[i],a[i+1]);return b;}
  catch(JSONException e){throw new IllegalArgumentException();}
 }
 void line(String label,boolean emph){
  TextView t=m.text(label,emph?16:14,emph?m.fg:m.muted,emph);m.pad(t,5,8);t.setTextIsSelectable(true);feed.addView(t);
 }
 void welcome(){
  feed.removeAllViews();feed.setGravity(Gravity.CENTER_VERTICAL);
  LinearLayout examplesRow=new LinearLayout(m){
   int mode=-1;
   @Override protected void onMeasure(int w,int h){
    int target=m.shortWide()&&MeasureSpec.getSize(w)>=m.dp(540)?1:0;
    if(mode!=target){
     mode=target;setOrientation(mode==1?HORIZONTAL:VERTICAL);
     for(int i=0;i<getChildCount();i++){
      LinearLayout.LayoutParams item=(LinearLayout.LayoutParams)getChildAt(i).getLayoutParams();
      item.width=mode==1?0:-1;item.weight=mode;
     }
    }
    super.onMeasure(w,h);
   }
  };
  LinearLayout hero=m.row(true);hero.setGravity(Gravity.CENTER_HORIZONTAL);m.pad(hero,6,6);
  NavIcon mark=new NavIcon(m,HomeSwipe.AI,false);mark.p.setColor(m.green);
  m.add(hero,mark,m.dp(40),m.dp(40),0,3);
  mark.setVisibility(m.shortWide()?View.GONE:View.VISIBLE);
  hero.addOnLayoutChangeListener((v,l,t,r,b,ol,ot,or,ob)->mark.setVisibility(m.shortWide()?View.GONE:View.VISIBLE));
  TextView title=m.text("想找哪段回忆？",23,m.fg,true);title.setGravity(Gravity.CENTER);m.pad(title,0,12);
  hero.addView(title);
  String[][] examples={{"找去年海边的日落","找去年海边的日落，最多 12 张"},{"回顾往年今日","往年今日"},{"一起整理人物","人物列表"}};
  int i=0;
  for(String[] pair:examples){
   LinearLayout row=m.row(false);row.setGravity(Gravity.CENTER_VERTICAL);m.pad(row,12,5);
   row.setBackground(m.touchSurface(m.surface,17));row.setOnClickListener(v->fill(pair[1]));
   NavIcon symbol=new NavIcon(m,new int[]{0,1,2}[i++],false);symbol.p.setColor(m.green);
   m.add(row,symbol,m.dp(20),m.dp(20),0,4);
   TextView t=m.text(pair[0],15,m.fg,false);m.pad(t,7,8);m.add(row,t,0,-2,1,0);
   m.add(row,Ui.icon(m,"next",18,m.muted),m.dp(18),m.dp(18),0,4);
   m.add(examplesRow,row,-1,-2,0,5);
  }
  hero.addView(examplesRow,-1,-2);feed.addView(hero,-1,-2);
 }
 static CharSequence formatted(String raw){
  SpannableStringBuilder out=new SpannableStringBuilder();
  java.util.regex.Matcher parts=java.util.regex.Pattern.compile("(?m)^(#{1,4}) +(.+)$|\\*\\*(.+?)\\*\\*|\\x60([^\\x60\\n]+)\\x60|^[-*] +").matcher(raw);
  int at=0;
  while(parts.find()){
   out.append(raw,at,parts.start());int start=out.length();at=parts.end();
   if(parts.group(1)!=null){
    out.append(parts.group(2).replace("**",""));out.setSpan(new android.text.style.RelativeSizeSpan(1.14f),start,out.length(),33);
   }else if(parts.group(3)!=null)out.append(parts.group(3));
   else if(parts.group(4)!=null){
    out.append(parts.group(4));out.setSpan(new android.text.style.TypefaceSpan("monospace"),start,out.length(),33);continue;
   }else{out.append("•  ");continue;}
   out.setSpan(new android.text.style.StyleSpan(android.graphics.Typeface.BOLD),start,out.length(),33);
  }
  return out.append(raw,at,raw.length());
 }
 void bubble(String text,boolean mine,int index){
  LinearLayout outer=m.row(false);outer.setGravity(mine?Gravity.END:Gravity.START);m.pad(outer,2,3);
  TextView msg=m.text("",16,m.fg,false);msg.setText(mine?text:formatted(text));msg.setLineSpacing(m.dp(3),1);
  msg.setTextIsSelectable(true);
  if(mine){
   msg.setMaxWidth((int)(Math.min(m.getResources().getDisplayMetrics().widthPixels,m.dp(700))*.79));
   msg.setBackground(m.fill(m.pale,21));m.pad(msg,15,11);
  }else m.pad(msg,4,4);
  outer.addView(msg);feed.addView(outer,-1,-2);
  LinearLayout actions=m.row(false);actions.setGravity(mine?Gravity.END:Gravity.START);
  m.add(actions,icon("复制","copy",()->{
   m.getSystemService(android.content.ClipboardManager.class).setPrimaryClip(android.content.ClipData.newPlainText("消息",text));
   m.toast("已复制");
  }),m.dp(39),m.dp(36),0,0);
  if(mine&&index>=0)m.add(actions,icon("编辑问题","edit",()->edit(index,text)),m.dp(39),m.dp(36),0,0);
  feed.addView(actions,-1,-2);
 }

 void connect(){
  if(busy)return;
  if(!m.online){status.setText("电脑未连接，点此连接");return;}
  library.clear();for(Vault.Item x:m.vault.list)library.put(x.id,x);
  request(obj("action","open"));
 }
 void enabled(boolean b){
  send.setVisibility(b&&!waiting?View.VISIBLE:View.GONE);stop.setVisibility(b&&!waiting?View.GONE:View.VISIBLE);
  busy=!b;
  if(!m.visiblePage(HomeSwipe.AI)&&m.deck.assistant==this)m.deck.invalidatePage(4);
  send.setEnabled(b&&!waiting);local.setEnabled(b&&!waiting);
  input.setEnabled(outgoing!=null||b&&!waiting);stop.setEnabled(!b||waiting);
  for(int i=0;i<controls.getChildCount();i++)controls.getChildAt(i).setEnabled(b&&!waiting);
 }
 void ask(boolean chat){
  String text=input.getText().toString().trim();
  if(text.isEmpty()||busy||waiting)return;
  if(sid.isEmpty()){if(m.online)connect();else connectionInfo();return;}
  m.getSystemService(android.view.inputmethod.InputMethodManager.class).hideSoftInputFromWindow(input.getWindowToken(),0);
  input.clearFocus();
  if(current!=null&&!current.optJSONObject("chat").optString("saved").isEmpty()){m.toast("这段对话已成册，请点右上角新建对话");return;}
  JSONObject body=obj("action","chat","offline",!chat,"stream",chat,"text",text);
  JSONArray turns=current==null?null:current.optJSONObject("chat").optJSONArray("turns");
  if(editing>=0){
   if(turns==null||editing>=turns.length()){m.toast("对话已变化，请重新编辑");return;}
   body=obj("action","chat","offline",!chat,"stream",chat,"text",text,"editIndex",editing,
       "editOriginal",turns.optJSONObject(editing).optString("text"),"editLength",turns.length());
   feed.removeAllViews();
   for(int i=0;i<editing;i++)renderTurn(turns.optJSONObject(i),i);
  }else if(turns!=null&&turns.length()==0)feed.removeAllViews();
  outgoing=text;
  cancelEdit.setVisibility(View.GONE);
  input.setText("");
  feed.setGravity(Gravity.TOP);bubble(text,true,-1);
  partial=m.text("正在处理…",16,m.fg,false);partial.setLineSpacing(m.dp(3),1);
  m.pad(partial,6,8);feed.addView(partial,-1,-2);
  scroller.post(()->scroller.fullScroll(View.FOCUS_DOWN));
  request(body);
 }
 void cancel(){
  deferredReview=null;sequence++;waiting=false;finishQuestion(false);enabled(true);
  if(current!=null)render(current);
  status.setText("已停止，已发出的请求可能仍会计费");
  new Thread(()->{try{new Wireless(m).send(m.vault.address(),"assistant",obj("action","stop"));}catch(Exception ignored){}}).start();
 }
 void request(JSONObject data){
  String action=data.optString("action");
  if(busy||waiting&&!action.equals("keep_results")&&!action.equals("approve"))return;
  try{data.put("sid",sid);if(action.equals("open")||action.equals("new"))data.put("currentOnly",true);}catch(Exception e){return;}
  int ticket=++sequence;
  offset=scroller.getScrollY();enabled(false);status.setText("正在等待电脑…");
  if(action.equals("approve")&&partial!=null)poll(ticket,data.optString("ticket"));
  m.jobs.execute(()->{
   try{
    JSONObject result=new Wireless(m).send(m.vault.address(),"assistant",data);
    m.ui(()->{
     if(ticket!=sequence||!attached())return;
     waiting=false;enabled(true);
     if(result.has("error")){finishQuestion(false);if(current!=null)render(current);status.setText(result.optString("error"));return;}
     JSONObject chat=result.optJSONObject("chat");
     if(chat==null){finishQuestion(false);status.setText("请重新连接");return;}
     if(!sid.equals(chat.optString("sid"))||action.equals("new")||action.equals("open"))consentScope="";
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
     if(result.has("review")){
      JSONObject review=result.optJSONObject("review");
      if(review.optBoolean("localOnly")||(review.optBoolean("local")&&review.optBoolean("hasResults"))){
       request(obj("action","keep_results","ticket",review.optString("ticket")));return;
      }
      if(!toolScope(result).isEmpty()){toolPrompt(result);return;}
      if(action.equals("chat")&&data.optBoolean("stream")&&review.optBoolean("stream")&&review.optBoolean("chat")
          &&!review.optBoolean("hasResults",true)&&review.optInt("count",-1)==0&&chat.isNull("budget")
          &&current!=null&&!current.optString("endpoint").isEmpty()
          &&review.optString("url").equals(current.optString("endpoint"))&&review.optString("model").equals(current.optString("model"))){
       request(obj("action","approve","ticket",review.optString("ticket"),"agree",true,"noBudget",true));return;
      }
      review(result);return;
     }
     if(action.equals("keep_results")||action.equals("chat")||action.equals("ask")||action.equals("approve"))finishQuestion(true);
     if(action.equals("new")){endEdit(false);if(!keepDraft)input.setText(chat.optString("draft"));}
     keepDraft=false;
     if(scope.equals("idea")&&action.equals("new")){
      m.vault.pref.edit().remove("assistant.idea").apply();m.deck.invalidatePage(1);
     }
     current=result;
     grantEnd=result.has("grantSeconds")?android.os.SystemClock.elapsedRealtime()+1000L*result.optInt("grantSeconds"):-1;
     render(result);
     if(result.optJSONObject("books")!=null){
      synchronized(m.vault.pref){m.vault.pref.edit().putString("books.desktop",result.optJSONObject("books").toString()).apply();}
      m.deck.invalidatePage(1);
     }
     if(action.equals("omit"))scroller.post(()->scroller.scrollTo(0,offset));
    });
   }catch(Exception e){
    m.ui(()->{if(ticket==sequence&&attached()){
     waiting=false;finishQuestion(false);enabled(true);
     if(current!=null)render(current);
     status.setText("未接通。检查同一 Wi-Fi、电脑助手授权和版本。草稿未补发。");
    }});
   }
  });
 }
 static String toolScope(JSONObject result){
  JSONObject r=result.optJSONObject("review"),chat=result.optJSONObject("chat");
  String url=result.optString("endpoint"),model=result.optString("model");
  if(r==null||chat==null||!chat.isNull("budget")||chat.optString("sid").isEmpty()||url.isEmpty()||model.isEmpty()
   ||!r.optBoolean("chat")||!r.optBoolean("hasResults")||r.optBoolean("probe")||r.optBoolean("localOnly")
   ||r.optInt("count",-1)!=0||r.optJSONArray("pictures")==null||r.optJSONArray("pictures").length()!=0
   ||!url.equals(r.optString("url"))||!model.equals(r.optString("model"))||r.optString("ticket").isEmpty())return "";
  return new JSONArray().put(chat.optString("sid")).put(url).put(model).toString();
 }
 void toolChoice(JSONObject result,boolean forward,boolean remember){
  if(!attached()||!sid.equals(result.optJSONObject("chat").optString("sid")))return;
  String key=toolScope(result);if(key.isEmpty())return;
  if(remember){consentScope=key;forwardResults=forward;}
  String ticket=result.optJSONObject("review").optString("ticket");
  request(forward?obj("action","approve","ticket",ticket,"agree",true,"noBudget",true):
          obj("action","keep_results","ticket",ticket));
 }
 void toolPrompt(JSONObject result){
  String key=toolScope(result);
  if(!key.isEmpty()&&key.equals(consentScope)){toolChoice(result,forwardResults,false);return;}
  waiting=true;enabled(true);
  if(m.deck.slot!=HomeSwipe.AI||!m.foreground){deferredReview=result;return;}
  JSONObject r=result.optJSONObject("review");
  status.setText("请选择照片");
  LinearLayout body=m.row(true);m.pad(body,20,6);
  Prompt.line(m,body,r.optString("summary"),m.green,true);
  Prompt.line(m,body,"继续会把工具返回的文字发给 "+r.optString("model")+"，可能计费。不发送照片。",m.fg,false);
  Prompt.line(m,body,r.optString("url"),m.muted,false);
  TextView detail=m.text(r.optString("text"),13,m.muted,false);detail.setVisibility(View.GONE);
  body.addView(m.button("查看发送内容",false,()->detail.setVisibility(detail.getVisibility()==View.VISIBLE?View.GONE:View.VISIBLE)));
  body.addView(detail);
  CheckBox remember=Prompt.check(m);remember.setText("本次对话不再提醒");remember.setTextColor(m.fg);body.addView(remember);
  Prompt.line(m,body,"勾选后，本对话后续的工具结果将沿用这次选择。",m.muted,false);
  new Prompt(m).setTitle("继续分析这些结果？").setView(body)
   .setNegativeButton("仅本机查看",(d,i)->toolChoice(result,false,remember.isChecked()))
   .setPositiveButton("继续分析",(d,i)->toolChoice(result,true,remember.isChecked()))
   .setOnCancelListener(d->toolChoice(result,false,false)).show();
 }
 void review(JSONObject result){
  partial=null;waiting=true;enabled(true);
  JSONObject r=result.optJSONObject("review"),c=result.optJSONObject("chat");
  feed.removeAllViews();
  status.setText("发送前核对  "+r.optString("purpose"));
  line(r.optString("url")+"\n"+r.optString("model"),true);
  line("仅发送下面的文字，无图片。请检查是否含隐私信息。",false);
  if(r.optBoolean("hasResults")){
   line(r.optString("summary"),true);
   feed.addView(m.button("本机查看，不回传",false,()->request(obj("action","keep_results","ticket",r.optString("ticket")))));
  }
  TextView details=m.text(r.optString("text"),13,m.muted,false);details.setVisibility(View.GONE);
  feed.addView(m.button("查看请求全文",false,()->details.setVisibility(details.getVisibility()==View.GONE?View.VISIBLE:View.GONE)));
  feed.addView(details);
  if(c.isNull("budget")){
   line("继续会把本轮内容发给上方服务，可能计费。",false);
   feed.addView(m.button("仅发送这一次",true,()->request(obj("action","approve","ticket",r.optString("ticket"),"agree",true,"noBudget",true))));
   feed.addView(m.button("取消",false,this::cancel));scroller.scrollTo(0,0);return;
  }
  line("本对话已设置预算，按服务端保证的上限预留。已预留 "+c.optInt("reserved")+" 分。",false);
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
 void renderTurn(JSONObject t,int i){
   bubble(t.optString("text"),true,i);
   JSONArray tools=t.optJSONArray("tools");
   if(tools!=null&&tools.length()>0){
    StringBuilder label=new StringBuilder("已使用 ");
    for(int j=0;j<tools.length();j++)label.append(j>0?"、":"").append(tools.optString(j));
    TextView meta=m.text(label.toString(),12,m.muted,false);m.pad(meta,5,3);feed.addView(meta);
    if(current!=null&&current.optJSONObject("chat")!=null&&current.optJSONObject("chat").optJSONArray("turns")!=null&&i==current.optJSONObject("chat").optJSONArray("turns").length()-1)Motion.rise(meta,m.dp(6),170);
   }
   bubble(t.optString("reply"),false,-1);
   if(!t.optString("delta").isEmpty())line(t.optString("delta"),false);
 }
 long grantEnd=-1;
 String lastGrant="";
 final Runnable grantTick=this::updateGrant;
 void updateGrant(){
  status.removeCallbacks(grantTick);
  if(!attached()||current==null||busy||waiting||!status.getText().toString().equals(lastGrant))return;
  showGrant(current);
 }
 void showGrant(JSONObject result){
  status.removeCallbacks(grantTick);
  long left=Math.max(0,grantEnd-android.os.SystemClock.elapsedRealtime());
  String time=grantEnd<0?"":left==0?"授权已到期":"还剩 "+((left+59999)/60000)+" 分钟";
  String model=result.optString("model");
  lastGrant=model+(time.isEmpty()?"":"    "+time)+(result.optString("endpoint").isEmpty()?"":"    可能计费");
  status.setText(lastGrant);
  if(left>0)status.postDelayed(grantTick,(left-1)%60000+1);
 }
 void render(JSONObject result){
  JSONObject c=result.optJSONObject("chat");
  if(c==null)return;
  partial=null;feed.removeAllViews();feed.setGravity(Gravity.TOP);
  showGrant(result);
  JSONArray turns=c.optJSONArray("turns"),photos=c.optJSONArray("rows"),removed=c.optJSONArray("omitted");
  if(turns.length()==0)welcome();
  int lastStart=0;
  for(int i=0;i<turns.length();i++){
   lastStart=feed.getChildCount();
   JSONObject t=turns.optJSONObject(i);
   renderTurn(t,i);
  }
  if(turns.length()>0){
   View last=feed.getChildAt(lastStart);
   scroller.post(()->{if(current==result)scroller.scrollTo(0,last.getTop());});
  }
  if(photos.length()==0)return;
  if(!result.optString("conditions").isEmpty())line(result.optString("conditions"),true);
  boolean saved=!c.optString("saved").isEmpty();
  List<String> omit=new ArrayList<>(),picked=new ArrayList<>();
  for(int i=0;i<removed.length();i++)omit.add(removed.optString(i));
  for(int i=0;i<photos.length();i++){
   JSONObject p=photos.optJSONObject(i);Vault.Item photo=library.get(p.optString("id"));
   if(photo==null||!photo.key().equals(photo.tag+"-"+p.optString("version"))){
    line("部分预览已变化，请更新预览后再核对。",false);return;
   }
  }
  int cols=m.getResources().getConfiguration().screenWidthDp>=540?4:3;
  LinearLayout row=null;
  LinearLayout candidates=m.row(true);
  TextView handle=m.text("候选照片  "+photos.length()+" 张",15,m.fg,true);Ui.end(m,handle,"up");
  m.pad(handle,12,12);handle.setBackground(m.fill(m.pale,18));feed.addView(handle);feed.addView(candidates,-1,-2);
  handle.setOnClickListener(v->{
   boolean show=candidates.getVisibility()!=View.VISIBLE;
   candidates.setVisibility(show?View.VISIBLE:View.GONE);
   Ui.end(m,handle,show?"up":"down");
   if(show)Motion.rise(candidates,m.dp(15),220);
  });
  if(turns.length()>0){
   JSONArray order=turns.optJSONObject(turns.length()-1).optJSONArray("pictureOrder");
   if(order!=null&&order.length()>0){
    LinearLayout links=m.row(false);candidates.addView(links);
    for(int k=0;k<Math.min(3,order.length());k++){
     String ref=order.optString(k);
     TextView link=m.button("图 "+(k+1),false,()->{
      View target=candidates.findViewWithTag("ref:"+ref);
      if(target!=null){target.requestRectangleOnScreen(new android.graphics.Rect(0,0,target.getWidth(),target.getHeight()));Motion.settle(target,.93f,180);}
     });
     m.add(links,link,0,-2,1,2);
    }
   }
  }
  if(!saved){
   TextView note=m.text("轻点查看，右上角选片，长按排除",12,m.muted,false);
   m.pad(note,5,7);candidates.addView(note);
  }
  for(int i=0;i<photos.length();i++){
   JSONObject p=photos.optJSONObject(i);String id=p.optString("id");
   Vault.Item photo=library.get(id);
   if(!omit.contains(id))picked.add(id);
   if(i%cols==0){row=m.row(false);candidates.addView(row,-1,-2);}
   FrameLayout tile=new FrameLayout(m){
    @Override protected void onMeasure(int w,int h){super.onMeasure(w,MeasureSpec.makeMeasureSpec(MeasureSpec.getSize(w),MeasureSpec.EXACTLY));}
   };
   tile.setTag("ref:"+id);tile.setBackground(m.fill(m.pale,12));tile.setClipToOutline(true);m.add(row,tile,0,-2,1,2);
   if(i==photos.length()-1)for(int n=1+i%cols;n<cols;n++)m.add(row,new View(m),0,1,1,2);
   ImageView preview=new Main.Thumbnail(m);preview.setScaleType(ImageView.ScaleType.CENTER_CROP);
   preview.setBackground(m.fill(m.pale,12));preview.setClipToOutline(true);
   preview.setContentDescription("第"+(i+1)+"张，"+p.optString("reason"));
   tile.addView(preview,-1,-1);
   TextView index=m.text(Integer.toString(i+1),12,Color.WHITE,true);
   index.setGravity(Gravity.CENTER);index.setBackground(m.fill(0x90000000,12));
   FrameLayout.LayoutParams tag=new FrameLayout.LayoutParams(m.dp(25),m.dp(23),Gravity.BOTTOM|Gravity.START);
   tag.setMargins(m.dp(6),0,0,m.dp(6));tile.addView(index,tag);
   if(!saved)preview.setOnLongClickListener(v->{
    if(!busy&&!waiting)new Prompt(m).setTitle("从候选中排除？").setMessage("本轮不再选择这张照片，原件和人物归属保持不变。")
     .setNegativeButton("取消",null).setPositiveButton("排除",(d,n)->request(obj("action","exclude","id",id))).show();
    return true;
   });
   m.guard(preview,photo);m.requestPreview(photo,true,()->attached()&&result==current,preview::setImageBitmap);
   Runnable showPhoto=()->{
    Dialog large=new Dialog(m,m.albumTheme());
    ImageView image=new ImageView(m);image.setBackgroundColor(Color.BLACK);
    image.setImageDrawable(preview.getDrawable());
    image.setOnClickListener(e->large.dismiss());
    large.setContentView(image);large.show();large.getWindow().setLayout(-1,-1);
    m.images.execute(()->{
     Bitmap full=m.vault.preview(photo,1);
     if(full!=null)m.ui(()->{if(large.isShowing())image.setImageBitmap(full);});
    });
   };
   preview.setOnClickListener(v->showPhoto.run());
   if(id.equals(result.optString("focus")))preview.post(()->{if(attached()&&body.isShown()&&current==result)showPhoto.run();});
   boolean checked=!omit.contains(id);
   preview.setAlpha(checked?1f:.52f);
   if(!saved){
    TextView toggle=m.text(checked?"✓":"",14,Color.WHITE,true);
    toggle.setTag("pick"+i);toggle.setGravity(Gravity.CENTER);
    toggle.setContentDescription("第"+(i+1)+"张，"+(checked?"已选":"未选"));
    android.graphics.drawable.GradientDrawable indicator=m.fill(checked?(m.frost?0xff343337:m.aurora?0xff565ace:0xff147963):0x50000000,13);
    indicator.setStroke(Math.max(1,m.dp(1)),Color.WHITE);toggle.setBackground(indicator);
    FrameLayout hit=new FrameLayout(m);
    hit.addView(toggle,new FrameLayout.LayoutParams(m.dp(24),m.dp(24),Gravity.CENTER));
    hit.setOnClickListener(v->{
     if(busy||waiting)return;
     List<String> next=new ArrayList<>(omit);if(!next.remove(id))next.add(id);
     request(obj("action","omit","title",c.optString("title"),"ids",new JSONArray(next)));
    });
    tile.addView(hit,new FrameLayout.LayoutParams(m.dp(42),m.dp(42),Gravity.END|Gravity.TOP));
   }
  }
  if(saved){line("已建相册    "+c.optString("saved"),true);return;}
  if(!result.optBoolean("writable"))line("成册需电脑另行允许手机同步虚拟相册。",false);
  if(result.optBoolean("writable")&&!picked.isEmpty())feed.addView(m.button("核对成册    "+picked.size()+" 张",true,()->{
   EditText name=new EditText(m);m.styleInput(name,"相册名称");name.setText(c.optString("title"));
   new Prompt(m).setTitle("确认成册").setMessage("仅将已选的 "+picked.size()+" 张加入电脑虚拟相册，保留原件。")
   .setView(name).setNegativeButton("取消",null).setPositiveButton("确认成册",(d,i)->request(obj(
       "action","confirm","ids",new JSONArray(picked),"title",name.getText().toString()))).show();
  }));
 }
}
