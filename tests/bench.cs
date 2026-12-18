using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Animation;
class Bench {
 [STAThread] static void Main(){
 var bar=new Border{Background=Brushes.Aquamarine,Width=32,Height=32};
 var r=new TranslateTransform(); bar.RenderTransform=r;
 var window=new Window{Title="Pulse • test",Width=320,Height=128,Content=bar,Background=Brushes.MidnightBlue};
 r.BeginAnimation(TranslateTransform.XProperty,new DoubleAnimation(-120,120,TimeSpan.FromSeconds(1)){AutoReverse=true,RepeatBehavior=RepeatBehavior.Forever});
 window.ShowDialog();
 }
}
