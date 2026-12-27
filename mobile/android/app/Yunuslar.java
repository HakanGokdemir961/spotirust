import java.awt.*;
import java.awt.geom.Path2D;
import java.awt.image.BufferedImage;
import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import javax.imageio.ImageIO;

// Derleme sırasında masaüstünün ilk karesinden araç için sabit radyo kapağı üretir.
class Yunuslar {
    public static void main(String[] args) throws Exception {
        var resim = new BufferedImage(512, 512, BufferedImage.TYPE_INT_RGB);
        var g = resim.createGraphics();
        var mavi = new Color(0x42e3ff);
        var koyu = new Color(0x03121e);
        g.setPaint(new GradientPaint(0f, 0f, new Color(0x076081), 0f, 475f, koyu));
        g.fillRect(0,0,512,512);
        byte[] kare = Files.readAllBytes(Path.of(args[0]));
        var lcd = new BufferedImage(424,106,BufferedImage.TYPE_INT_RGB);
        for(int y=0;y<106;y++) {
            for(int x=0;x<424;x++) {
                int i = kare[y*424+x] & 255;
                lcd.setRGB(x,y,new Color(3+(i>>3),18+(i>>1),30+(i>>1)).getRGB());
            }
        }
        g.drawImage(lcd,-480,0,1370,388,null);
        g.setPaint(new GradientPaint(0f,270f,new Color(3,18,30,0),0f,405f,koyu));
        g.fillRect(0,270,512,242);
        g.setColor(mavi);
        g.setStroke(new BasicStroke(4f));
        g.drawRoundRect(15,15,481,481,32,32);
        g.setRenderingHint(RenderingHints.KEY_ANTIALIASING,RenderingHints.VALUE_ANTIALIAS_ON);
        var yunus = new Path2D.Float();
        yunus.moveTo(0,155);
        yunus.curveTo(34,126,46,130,59,124);
        yunus.curveTo(80,74,130,30,182,15);
        yunus.quadTo(173,-1,147,-15);
        yunus.quadTo(192,-24,225,8);
        yunus.curveTo(283,4,316,20,332,51);
        yunus.quadTo(365,68,356,74);
        yunus.quadTo(352,80,309,68);
        yunus.quadTo(268,74,224,61);
        yunus.quadTo(186,95,158,93);
        yunus.quadTo(170,85,176,65);
        yunus.quadTo(124,70,72,132);
        yunus.quadTo(84,149,76,173);
        yunus.quadTo(50,150,48,144);
        yunus.closePath();
        class Yunus { void ciz(double x, double y, double scale) {
            var t = g.getTransform();
            g.translate(x,y);
            g.scale(scale,scale);
            g.setColor(koyu);
            g.setStroke(new BasicStroke(9f));
            g.draw(yunus);
            g.setColor(new Color(0x88f6ff));
            g.fill(yunus);
            g.setColor(koyu);
            g.fillOval(300,40,8,8);
            g.setTransform(t);
        }}
        new Yunus().ciz(54d,104d,1.10d);
        new Yunus().ciz(228d,243d,0.60d);
        g.setColor(mavi);
        g.setFont(new Font("Monospaced",Font.BOLD,62));
        g.drawString("SPOTIRUST",88,430);
        g.setFont(new Font("Monospaced",Font.BOLD,23));
        g.drawString("Y U N U S L A R",151,469);
        g.setColor(new Color(1,19,31,44));
        for(int y=0;y<512;y+=4) g.fillRect(0,y,512,1);
        g.dispose();
        var cikti = new File(args[1]);
        cikti.getParentFile().mkdirs();
        ImageIO.write(resim, "png", cikti);
    }
}
