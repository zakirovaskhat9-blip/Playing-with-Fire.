package pwf;

import java.nio.file.*;
import java.util.*;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.rendering.v1.HudRenderCallback;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keybinding.v1.KeyBindingHelper;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.option.KeyBinding;
import net.minecraft.client.util.InputUtil;
import net.minecraft.entity.Entity;
import net.minecraft.entity.ItemEntity;
import net.minecraft.entity.mob.HostileEntity;
import net.minecraft.entity.player.PlayerEntity;
import net.minecraft.entity.projectile.PersistentProjectileEntity;
import net.minecraft.registry.Registries;
import net.minecraft.text.Text;
import net.minecraft.util.hit.BlockHitResult;
import net.minecraft.util.hit.HitResult;
import net.minecraft.util.math.Vec3d;
import org.lwjgl.glfw.GLFW;

public final class Coordinates implements ClientModInitializer {
    private static final Path DIR = Path.of(System.getenv().getOrDefault("LOCALAPPDATA",
        Path.of(System.getProperty("user.home"),".local","share").toString()),"PlayingWithFire");
    private static final Path STATE = DIR.resolve("minecraft.state");
    private static final Path REQUEST = DIR.resolve("minecraft.look");
    private KeyBinding toggle;
    private boolean enabled = true;
    private String session;
    private String hud = "";
    private int ticks;
    private Object world;

    public void onInitializeClient() {
        toggle = KeyBindingHelper.registerKeyBinding(new KeyBinding("Playing with Fire: координаты",
            InputUtil.Type.KEYSYM,GLFW.GLFW_KEY_F8,"Playing with Fire"));
        ClientTickEvents.END_CLIENT_TICK.register(this::tick);
        HudRenderCallback.EVENT.register((canvas,delta) -> {
            MinecraftClient mc=MinecraftClient.getInstance();
            if(session!=null && mc.player!=null && mc.world==world && !mc.options.hudHidden && !hud.isEmpty()) {
                canvas.drawTextWithShadow(mc.textRenderer,hud,6,6,0xFFFFBD80);
            }
        });
    }

    private static String xyz(Vec3d v) {
        return String.format(Locale.ROOT,"%.2f %.2f %.2f",v.x,v.y,v.z);
    }
    private void tick(MinecraftClient mc) {
        var p = mc.player;
        var level = mc.world;
        if (world != level || p == null) {
            if(session!=null) try { Files.deleteIfExists(STATE); } catch (Exception ignored) {}
            session = null;
            hud = "";
            world = level;
        }
        if (p == null || level == null) return;
        if (enabled && session == null) {
            session=UUID.randomUUID().toString();
            ticks=0;
            p.sendMessage(Text.literal("PWF • координаты доступны на этом ПК. F8 — отключить"),true);
        }
        while (toggle.wasPressed()) {
            enabled = !enabled;
            session = enabled ? UUID.randomUUID().toString() : null;
            hud = "";
            p.sendMessage(Text.literal(session == null ? "PWF • координаты выключены" :
                "PWF • координаты на этом ПК включены. F8 — выключить"),false);
            ticks = 0;
            if (session == null) try { Files.deleteIfExists(STATE); } catch (Exception ignored) {}
        }
        if (session == null || ticks++ % 10 != 0) return;
        try {
            Files.createDirectories(DIR);
            boolean solo = mc.isInSingleplayer() && mc.getServer() != null && !mc.getServer().isRemote();
            var items = new TreeMap<String,Entity>();
            Vec3d eye = p.getEyePos();
            Vec3d view = p.getRotationVec(1.0f);
            for (Entity e : level.getEntities()) {
                if (e == p || !e.isAlive() || e.isSpectator() || e.isInvisible() ||
                    p.squaredDistanceTo(e)>1024 || !p.canSee(e)) continue;
                if (view.dotProduct(e.getBoundingBox().getCenter().subtract(eye).normalize()) < 0.82) continue;
                String kind = e instanceof ItemEntity ? "item" :
                    e instanceof PersistentProjectileEntity ? "arrow" :
                    e instanceof HostileEntity ? "mob" : e instanceof PlayerEntity ? "player" : "";
                if (kind.isEmpty()) continue;
                Entity old = items.get(kind);
                if (old == null || p.squaredDistanceTo(e)<p.squaredDistanceTo(old)) items.put(kind,e);
            }
            StringBuilder s = new StringBuilder(session+" "+(solo?"solo":"server")+"\nself "+xyz(p.getPos())+"\n");
            hud = "XYZ  "+p.getBlockX()+"  "+p.getBlockY()+"  "+p.getBlockZ();
            if (mc.crosshairTarget instanceof BlockHitResult hit && hit.getType()==HitResult.Type.BLOCK) {
                var pos = hit.getBlockPos();
                hud += "   /   "+pos.getX()+"  "+pos.getY()+"  "+pos.getZ();
                s.append("block ").append(pos.getX()+" "+pos.getY()+" "+pos.getZ()+" ")
                  .append(Registries.BLOCK.getId(level.getBlockState(pos).getBlock())).append('\n');
            }
            items.forEach((key,e)->s.append(key+" "+xyz(e.getPos())+" "+
                (e instanceof ItemEntity item ? Registries.ITEM.getId(item.getStack().getItem()) :
                Registries.ENTITY_TYPE.getId(e.getType()))+" "+e.getId()+"\n"));
            Path tmp = Files.createTempFile(DIR,"pos",".tmp");
            try {
                Files.writeString(tmp,s);
                Files.move(tmp,STATE,StandardCopyOption.REPLACE_EXISTING);
            } finally { Files.deleteIfExists(tmp); }
            if (solo && !mc.isPaused() && mc.currentScreen==null && Files.isRegularFile(REQUEST) && Files.size(REQUEST)<128) {
                long age = System.currentTimeMillis()-Files.getLastModifiedTime(REQUEST).toMillis();
                String request = Files.readString(REQUEST);
                Files.deleteIfExists(REQUEST);
                if (age<0 || age>5000) return;
                Entity item=items.get("item");
                if(item==null || !request.equals(session+" item "+item.getId())) return;
                Vec3d d = item.getBoundingBox().getCenter().subtract(eye);
                p.setYaw((float)Math.toDegrees(Math.atan2(-d.x,d.z)));
                p.setPitch((float)-Math.toDegrees(Math.atan2(d.y,Math.hypot(d.x,d.z))));
                p.sendMessage(Text.literal("PWF • поворот к предмету"),true);
            }
        } catch (Exception err) {
            enabled=false;
            session=null;
            p.sendMessage(Text.literal("PWF • проверьте доступ к папке PlayingWithFire"),false);
        }
    }
}
