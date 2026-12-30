package gravel;

import java.util.ArrayList;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;
import org.bukkit.inventory.FurnaceRecipe;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.Recipe;
import org.bukkit.inventory.ShapedRecipe;
import org.bukkit.inventory.ShapelessRecipe;

final class Recipes {
    private static List<Recipe> known;

    private Recipes() {
    }

    static List<Recipe> all() {
        if(known == null) {
            known = Host.<List<Object>>call("recipes.all").stream().map(entry -> read(Nbt.map(entry))).collect(Collectors.toList());
        }

        return known;
    }

    static List<Recipe> forItem(ItemStack result) {
        return all().stream().filter(recipe -> matches(recipe.getResult(), result)).collect(Collectors.toList());
    }

    private static boolean matches(ItemStack made, ItemStack wanted) {
        return made.getType() == wanted.getType() && (wanted.getDurability() < 0 || made.getDurability() == wanted.getDurability());
    }

    static Recipe making(ItemStack result, ItemStack[] grid) {
        if(result == null) {
            return null;
        }

        for(Recipe recipe : all()) {
            if(recipe.getResult().isSimilar(result) && !(recipe instanceof FurnaceRecipe)) {
                return recipe;
            }
        }

        ShapelessRecipe ret = new ShapelessRecipe(result);
        for(ItemStack stack : grid) {
            if(stack != null) {
                ret.addIngredient(stack.getData());
            }
        }

        return ret;
    }

    private static Recipe read(Map<String, Object> saved) {
        ItemStack result = Items.read(saved.get("result"));
        List<ItemStack> parts = Nbt.list(saved.get("parts")).stream().map(Items::read).collect(Collectors.toList());
        int width = Nbt.number(saved.get("width"), 0);
        if(width < 0) {
            return new FurnaceRecipe(result, parts.get(0).getType(), parts.get(0).getDurability());
        }

        if(width == 0) {
            ShapelessRecipe ret = new ShapelessRecipe(result);
            parts.forEach(part -> ret.addIngredient(part.getType(), part.getDurability()));
            return ret;
        }

        return shaped(result, parts, width);
    }

    private static Recipe shaped(ItemStack result, List<ItemStack> parts, int width) {
        List<String> rows = new ArrayList<>();
        for(int start = 0; start < parts.size(); start += width) {
            StringBuilder row = new StringBuilder();
            for(int idx = start; idx < start + width; idx++) {
                row.append(parts.get(idx) == null ? ' ' : (char) ('a' + idx));
            }

            rows.add(row.toString());
        }

        ShapedRecipe ret = new ShapedRecipe(result).shape(rows.toArray(new String[0]));
        for(int idx = 0; idx < parts.size(); idx++) {
            ItemStack part = parts.get(idx);
            if(part != null) {
                ret.setIngredient((char) ('a' + idx), part.getType(), part.getDurability());
            }
        }

        return ret;
    }

    static boolean add(Recipe recipe) {
        Map<String, Object> saved = new LinkedHashMap<>();
        saved.put("result", Items.write(recipe.getResult()));
        List<Object> parts = new ArrayList<>();
        int width = 0;
        if(recipe instanceof FurnaceRecipe) {
            width = -1;
            parts.add(Items.write(((FurnaceRecipe) recipe).getInput()));
        }

        if(recipe instanceof ShapelessRecipe) {
            ((ShapelessRecipe) recipe).getIngredientList().forEach(part -> parts.add(Items.write(part)));
        }

        if(recipe instanceof ShapedRecipe) {
            ShapedRecipe shaped = (ShapedRecipe) recipe;
            width = shaped.getShape()[0].length();
            for(char letter : String.join("", shaped.getShape()).toCharArray()) {
                parts.add(Items.write(shaped.getIngredientMap().get(letter)));
            }
        }

        saved.put("width", width);
        saved.put("parts", parts);
        all().add(recipe);
        Host.call("recipes.add", saved);

        return true;
    }

    static void clear() {
        Host.call("recipes.clear");
        known = new ArrayList<>();
    }

    static void reset() {
        Host.call("recipes.reset");
        known = null;
    }

    static Iterator<Recipe> walk() {
        Iterator<Recipe> inner = new ArrayList<>(all()).iterator();

        return new Iterator<Recipe>() {
            private int at = -1;

            @Override
            public boolean hasNext() {
                return inner.hasNext();
            }

            @Override
            public Recipe next() {
                at++;

                return inner.next();
            }

            @Override
            public void remove() {
                Host.call("recipes.remove", at);
                all().remove(at);
                at--;
            }
        };
    }
}
