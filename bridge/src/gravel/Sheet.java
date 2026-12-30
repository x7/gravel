package gravel;

import java.awt.Image;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import org.bukkit.World;
import org.bukkit.map.MapCanvas;
import org.bukkit.map.MapCursor;
import org.bukkit.map.MapCursorCollection;
import org.bukkit.map.MapFont;
import org.bukkit.map.MapPalette;
import org.bukkit.map.MapRenderer;
import org.bukkit.map.MapView;

public final class Sheet implements MapView {
    private static final int SIDE = 128;
    private static final Map<Integer, Sheet> ALL = new ConcurrentHashMap<>();
    private final int id;
    private final MapRenderer own = new MapRenderer() {
        @Override
        public void render(MapView map, MapCanvas canvas, org.bukkit.entity.Player player) {
        }
    };
    private final List<MapRenderer> renderers = new ArrayList<>(Arrays.asList(own));
    private final Map<Integer, Paper> papers = new HashMap<>();

    private Sheet(int id) {
        this.id = id;
    }

    static Sheet of(int id) {
        return Host.call("map.get", id, "scale") == null ? null : ALL.computeIfAbsent(id, Sheet::new);
    }

    static void draw() {
        if(ALL.values().stream().noneMatch(Sheet::isDrawn)) {
            return;
        }

        List<Integer> holders = Host.call("map.holders");
        for(int idx = 0; idx < holders.size(); idx += 2) {
            Sheet sheet = ALL.get(holders.get(idx + 1));
            Person person = Beings.person(holders.get(idx));
            if(sheet != null && person != null && sheet.isDrawn()) {
                sheet.draw(person);
            }
        }
    }

    private boolean isDrawn() {
        return renderers.size() != 1 || renderers.get(0) != own;
    }

    private void draw(Person person) {
        papers.keySet().removeIf(viewer -> Beings.person(viewer) == null);
        Paper paper = papers.computeIfAbsent(person.getEntityId(), viewer -> new Paper());
        for(MapRenderer renderer : new ArrayList<>(renderers)) {
            renderer.render(this, paper, person);
        }

        paper.send(person);
    }

    private int number(String key) {
        return Host.number("map.get", id, key);
    }

    private void set(String key, int value) {
        Host.post("map.set", id, key, value);
    }

    @Override
    public short getId() {
        return (short) id;
    }

    @Override
    public boolean isVirtual() {
        return isDrawn();
    }

    @Override
    public Scale getScale() {
        return Scale.valueOf((byte) number("scale"));
    }

    @Override
    public void setScale(Scale scale) {
        set("scale", scale.getValue());
    }

    @Override
    public int getCenterX() {
        return number("x");
    }

    @Override
    public int getCenterZ() {
        return number("z");
    }

    @Override
    public void setCenterX(int x) {
        set("x", x);
    }

    @Override
    public void setCenterZ(int z) {
        set("z", z);
    }

    @Override
    public World getWorld() {
        return Realm.of(number("dimension"));
    }

    @Override
    public void setWorld(World world) {
        set("dimension", ((Realm) world).dimension);
    }

    @Override
    public List<MapRenderer> getRenderers() {
        return new ArrayList<>(renderers);
    }

    @Override
    public void addRenderer(MapRenderer renderer) {
        if(!renderers.contains(renderer)) {
            renderers.add(renderer);
            renderer.initialize(this);
        }
    }

    @Override
    public boolean removeRenderer(MapRenderer renderer) {
        return renderers.remove(renderer);
    }

    public final class Paper implements MapCanvas {
        private final byte[] pixels = new byte[SIDE * SIDE];
        private MapCursorCollection cursors = new MapCursorCollection();
        private int shown;

        @Override
        public MapView getMapView() {
            return Sheet.this;
        }

        @Override
        public MapCursorCollection getCursors() {
            return cursors;
        }

        @Override
        public void setCursors(MapCursorCollection wanted) {
            cursors = wanted;
        }

        @Override
        public void setPixel(int x, int y, byte color) {
            if(x >= 0 && y >= 0 && x < SIDE && y < SIDE) {
                pixels[y * SIDE + x] = color;
            }
        }

        @Override
        public byte getPixel(int x, int y) {
            return x < 0 || y < 0 || x >= SIDE || y >= SIDE ? 0 : pixels[y * SIDE + x];
        }

        @Override
        public byte getBasePixel(int x, int y) {
            return 0;
        }

        @Override
        public void drawImage(int x, int y, Image image) {
            int width = image.getWidth(null);
            byte[] bytes = MapPalette.imageToBytes(image);
            for(int idx = 0; idx < bytes.length; idx++) {
                setPixel(x + idx % width, y + idx / width, bytes[idx]);
            }
        }

        @Override
        public void drawText(int x, int y, MapFont font, String text) {
            if(!font.isValid(text)) {
                throw new IllegalArgumentException("text contains invalid characters");
            }

            Pen pen = new Pen(x, y);
            for(int idx = 0; idx < text.length(); idx++) {
                idx = pen.write(this, font, text, idx);
            }
        }

        private List<Integer> icons() {
            List<Integer> ret = new ArrayList<>();
            for(int idx = 0; idx < cursors.size(); idx++) {
                MapCursor cursor = cursors.getCursor(idx);
                if(cursor.isVisible()) {
                    ret.addAll(Arrays.asList((int) cursor.getX(), (int) cursor.getY(), (int) cursor.getDirection(), (int) cursor.getRawType()));
                }
            }

            return ret;
        }

        private void send(Person person) {
            List<Integer> icons = icons();
            int now = Arrays.hashCode(pixels) * 31 + icons.hashCode();
            if(now == shown) {
                return;
            }

            shown = now;
            Host.post("map.show", person.getEntityId(), id, pixels.clone(), icons.stream().mapToInt(Integer::intValue).toArray());
        }
    }

    private static final class Pen {
        private final int start;
        private int x;
        private int y;
        private byte color = 44;

        Pen(int x, int y) {
            start = x;
            this.x = x;
            this.y = y;
        }

        private int write(Paper paper, MapFont font, String text, int index) {
            char letter = text.charAt(index);
            if(letter == '\n') {
                x = start;
                y += font.getHeight() + 1;
                return index;
            }

            int end = letter == '\u00A7' ? text.indexOf(';', index) : -1;
            if(end > 0) {
                color = Byte.parseByte(text.substring(index + 1, end));
                return end;
            }

            MapFont.CharacterSprite sprite = font.getChar(letter);
            for(int spot = 0; spot < font.getHeight() * sprite.getWidth(); spot++) {
                int column = spot % sprite.getWidth();
                int row = spot / sprite.getWidth();
                if(sprite.get(row, column)) {
                    paper.setPixel(x + column, y + row, color);
                }
            }

            x += sprite.getWidth() + 1;

            return index;
        }
    }
}
