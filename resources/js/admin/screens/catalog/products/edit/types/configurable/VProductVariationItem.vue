<!-- `v-product-variation-item`, ported from resources/views/admin/catalog/products/edit/types/configurable.html -->
<script>
import { defineComponent } from 'vue'
import { $props } from '@admin/runtime'
import VMediaImages from '../../../../../../components/internal/media/images/VMediaImages.vue'

export default defineComponent({
    name: 'VProductVariationItem',
    components: { VMediaImages },

    props: [
        'variant',
        'attributes',
        'errors',
    ],

    data() {
        return {
            inventorySources: (($props().activeInventorySources)),
        }
    },

    created() {
        let inventories = {};

        this.inventorySources.forEach((source) => {
            const inventory = Array.isArray(this.variant.inventories)
                ? this.variant.inventories.find(inventory => inventory.inventory_source_id === source.id)
                : null;

            inventories[source.id] = inventory ? (inventory.qty || 0) : 0;
        });

        this.variant.inventories = inventories;
    },

    mounted() {
        if (
            typeof this.variant.id === 'string'
            || this.variant.id instanceof String
        ) {
            this.$refs.editVariantDrawer.open();
        }
    },

    computed: {
        /**
         * Whether this variant is the product's default variant.
         */
        isDefault() {
            return this.variant.id == this.$parent.defaultId;
        },

        /**
         * The quantity of this variant across all inventory sources.
         */
        totalQty() {
            let totalQty = 0;

            for (let key in this.variant.inventories) {
                totalQty += parseInt(this.variant.inventories[key]) || 0;
            }

            return totalQty;
        },

        /**
         * The first error the form holds for one of this variant's image files.
         */
        imageError() {
            const field = 'variants.' + this.variant.id + '.images.files.';

            const key = Object.keys(this.errors ?? {}).find(key => key.replace(/\[(.*?)\]/g, '.$1').startsWith(field));

            return this.errors?.[key];
        },
    },

    watch: {
        variant: {
            handler(newValue) {
                setTimeout(() => this.setFiles());
            },
            deep: true
        }
    },

    methods: {
        /**
         * The admin name of an attribute option.
         */
        optionName(attribute, optionId) {
            return attribute.options.find((option) => {
                return option.id == optionId;
            })?.admin_name;
        },

        /**
         * Apply the drawer's values to this variant and close the drawer.
         */
        update(params) {
            Object.assign(this.variant, params);

            this.$refs.editVariantDrawer.close();
        },

        /**
         * Put each new image on its input, so that it is submitted with the form.
         */
        setFiles() {
            this.variant.images.forEach((image, index) => {
                if (image.file instanceof File) {
                    image.is_new = 1;

                    const dataTransfer = new DataTransfer();

                    dataTransfer.items.add(image.file);

                    this.$refs[this.$.uid + '_imageInput_' + index][0].files = dataTransfer.files;
                } else {
                    image.is_new = 0;
                }
            });
        },

        /**
         * Ask the panel to remove this variant.
         */
        remove() {
            this.$emit('onRemoved', this.variant);
        },
    }
})
</script>

<template>
            <div class="flex justify-between gap-2.5 border-b border-slate-300 px-4 py-6 dark:border-gray-800">

                <!-- Information -->
                <div class="flex gap-2.5">
                    <!-- Form Hidden Fields -->
                    <input
                        type="hidden"
                        :name="'variants[' + variant.id + '][sku]'"
                        :value="variant.sku"
                    />

                    <input
                        type="hidden"
                        :name="'variants[' + variant.id + '][name]'"
                        :value="variant.name"
                    />

                    <input
                        type="hidden"
                        :name="'variants[' + variant.id + '][price]'"
                        :value="variant.price"
                    />

                    <input
                        type="hidden"
                        :name="'variants[' + variant.id + '][weight]'"
                        :value="variant.weight"
                    />

                    <input
                        type="hidden"
                        :name="'variants[' + variant.id + '][status]'"
                        :value="variant.status"
                    />

                    <template v-for="attribute in attributes">
                        <input
                            type="hidden"
                            :name="'variants[' + variant.id + '][' + attribute.code + ']'"
                            :value="variant[attribute.code]"
                        />
                    </template>

                    <template v-for="inventorySource in inventorySources">
                        <input
                            type="hidden"
                            :name="'variants[' + variant.id + '][inventories][' + inventorySource.id + ']'"
                            :value="variant.inventories[inventorySource.id]"
                        />
                    </template>

                    <template v-for="(image, index) in variant.images">
                        <input
                            type="hidden"
                            :name="'variants[' + variant.id + '][images][files][' + image.id + ']'"
                            v-if="! image.is_new"
                        />

                        <input
                            type="file"
                            :name="'variants[' + variant.id + '][images][files][]'"
                            :id="$.uid + '_imageInput_' + index"
                            class="hidden"
                            accept="image/*"
                            :ref="$.uid + '_imageInput_' + index"
                        />
                    </template>
                    <!-- Ends Form Hidden Fields -->

                    <!-- Selection Checkbox -->
                    <div class="select-none">
                        <input
                            type="checkbox"
                            :id="'variant_' + variant.id"
                            class="peer hidden"
                            v-model="variant.selected"
                        >

                        <label
                            class="icon-uncheckbox peer-checked:icon-checked cursor-pointer text-2xl peer-checked:text-blue-600"
                            :for="'variant_' + variant.id"
                        ></label>
                    </div>

                    <!-- Image -->
                    <div
                        class="relative h-15 max-h-15 w-full max-w-15 overflow-hidden rounded-sm"
                        :class="{'border border-dashed border-gray-300 dark:border-gray-800 dark:mix-blend-exclusion dark:invert': ! variant.images.length}"
                    >
                        <template v-if="! variant.images.length">
                            <img :src="$asset('images/product-placeholders/front.svg')">

                            <p class="absolute bottom-1.5 w-full text-center text-[6px] font-semibold text-gray-400">
                                {{ $t('admin::app.catalog.products.edit.types.configurable.image-placeholder') }}
    </p>
                        </template>

                        <template v-else>
                            <img :src="variant.images[0].url">

                            <span class="absolute bottom-px rounded-full bg-darkPink px-1.5 text-xs font-bold leading-normal text-white ltr:left-px rtl:right-px">
                                {{ variant.images.length }}
                            </span>
                        </template>
                    </div>

                    <!-- Details -->
                    <div class="grid place-content-start gap-1.5">
                        <p class="text-base font-semibold text-gray-800 dark:text-white">
                            {{ variant.name ?? 'N/A' }}
                        </p>

                        <p class="text-gray-600 dark:text-gray-300">
                            {{ ($t('admin::app.catalog.products.edit.types.configurable.sku')).replace(':sku', variant.sku) }}
                        </p>

                        <v-error-message
                            :name="'variants[' + variant.id + '].sku'"
                            v-slot="{ message }"
                        >
                            <p class="mt-1 text-xs italic text-red-600">
                                {{ message }}
                            </p>
                        </v-error-message>

                        <div class="flex place-items-start gap-1.5">
                            <span
                                class="label-active"
                                v-if="isDefault"
                            >
                                {{ $t('admin::app.catalog.products.edit.types.configurable.default') }}
    </span>

                            <p class="text-gray-600 dark:text-gray-300">
                                <span
                                    class="after:content-[',_'] last:after:content-['']"
                                    v-for='(attribute, index) in attributes'
                                >
                                    {{ attribute.admin_name + ': ' + optionName(attribute, variant[attribute.code]) }}
                                </span>
                            </p>
                        </div>

                        <!-- Price Error -->
                        <v-error-message
                            :name="'variants[' + variant.id + '].price'"
                            v-slot="{ message }"
                        >
                            <p class="mt-1 text-xs italic text-red-600">
                                {{ message }}
                            </p>
                        </v-error-message>

                        <!-- Image Error -->
                        <p
                            class="mt-1 text-xs italic text-red-600"
                            v-if="imageError"
                            v-text="imageError"
                        >
                        </p>
                    </div>
                </div>

                <!-- Actions -->
                <div class="grid place-content-start gap-1 text-right">
                    <p class="font-semibold text-gray-800 dark:text-white">
                        {{ $admin.formatPrice(variant.price) }}
                    </p>

                    <p class="font-semibold text-gray-800 dark:text-white">
                        {{ ($t('admin::app.catalog.products.edit.types.configurable.qty')).replace(':qty', totalQty) }}
                    </p>

                    <div class="flex gap-2.5">
                        <!-- Remove -->
                        <p
                            class="cursor-pointer text-red-600 transition-all hover:underline"
                            @click="remove"
                        >
                            {{ $t('admin::app.catalog.products.edit.types.configurable.delete-btn') }}
    </p>

                        <!-- Edit -->
                        <div>
                            <p
                                class="cursor-pointer text-emerald-600 transition-all hover:underline"
                                @click="$refs.editVariantDrawer.open()"
                            >
                                {{ $t('admin::app.catalog.products.edit.types.configurable.edit-btn') }}
    </p>

                            <!-- Edit Drawer -->
                            <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                                <form @submit="handleSubmit($event, update)">
                                    <!-- Edit Drawer -->
                                    <Drawer ref="editVariantDrawer" class="text-left"><template #header>
                                            <div class="flex items-center justify-between">
                                                <p class="text-xl font-medium dark:text-white">
                                                    {{ $t('admin::app.catalog.products.edit.types.configurable.edit.title') }}
    </p>

                                                <button class="primary-button ltr:mr-11 rtl:ml-11">
                                                    {{ $t('admin::app.catalog.products.edit.types.configurable.edit.save-btn') }}
    </button>
                                            </div>
                                        </template><template #content>
                                            <FormControl type="hidden" name="id" :value="variant.id" />
                                            <FormField>
                                                <FormLabel class="required">
                                                    {{ $t('admin::app.catalog.products.edit.types.configurable.edit.name') }}
    </FormLabel>
                                                <FormControl type="text" name="name" :value="variant.name" rules="required" :label="$t('admin::app.catalog.products.edit.types.configurable.edit.name')" />
                                                <FormError control-name="name" />
    </FormField>
                                            <FormField>
                                                <FormLabel class="required">
                                                    {{ $t('admin::app.catalog.products.edit.types.configurable.edit.sku') }}
    </FormLabel>
                                                <FormControl type="text" name="sku" rules="required" :value="variant.sku" :label="$t('admin::app.catalog.products.edit.types.configurable.edit.sku')" />
                                                <FormError control-name="sku" />
    </FormField>
                                            <div class="mb-2.5 flex gap-4">
                                                <FormField class="flex-1">
                                                    <FormLabel class="required">
                                                        {{ $t('admin::app.catalog.products.edit.types.configurable.edit.price') }}
    </FormLabel>
                                                    <FormControl type="text" name="price" :rules="{required: true, decimal: true, min_value: 0}" :value="variant.price" :label="$t('admin::app.catalog.products.edit.types.configurable.edit.price')" />
                                                    <FormError control-name="price" />
    </FormField>
                                                <FormField class="flex-1">
                                                    <FormLabel>
                                                        {{ $t('admin::app.catalog.products.edit.types.configurable.edit.status') }}
    </FormLabel>
                                                    <FormControl type="select" name="status" rules="required" :value="variant.status" :label="$t('admin::app.catalog.products.edit.types.configurable.edit.status')">
                                                        <option value="1">
                                                            {{ $t('admin::app.catalog.products.edit.types.configurable.edit.enabled') }}
    </option>

                                                        <option value="0">
                                                            {{ $t('admin::app.catalog.products.edit.types.configurable.edit.disabled') }}
    </option>
                                                    </FormControl>
                                                    <FormError control-name="status" />
    </FormField>
    </div>

                                            <FormField>
                                                <FormLabel class="required">
                                                    {{ $t('admin::app.catalog.products.edit.types.configurable.edit.weight') }}
    </FormLabel>
                                                <FormControl type="text" name="weight" :rules="{ required: true, regex: /^([0-9]*[1-9][0-9]*(\.[0-9]+)?|[0]+\.[0-9]*[1-9][0-9]*)$/ }" :value="variant.weight" :label="$t('admin::app.catalog.products.edit.types.configurable.edit.weight')" />
                                                <FormError control-name="weight" />
    </FormField>
                                            <!-- Inventories -->
                                            <div class="mt-5 grid">
                                                <p class="mb-2.5 font-semibold text-gray-800 dark:text-white">
                                                    {{ $t('admin::app.catalog.products.edit.types.configurable.edit.quantities') }}
    </p>

                                                <div class="mb-2.5 grid grid-cols-3 gap-4">
                                                    <FormField class="mb-0!" v-for="inventorySource in inventorySources">
                                                        <FormLabel>
                                                            {{ inventorySource.name }}
                                                        </FormLabel>
                                                        <v-field
                                                            type="text"
                                                            class="flex min-h-9.75 w-full rounded-md border bg-white px-3 py-1.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                                                            :class="[errors['inventories[' + inventorySource.id + ']'] ? 'border border-red-500' : '']"
                                                            :name="'inventories[' + inventorySource.id + ']'"
                                                            rules="numeric|min:0"
                                                            v-model="variant.inventories[inventorySource.id]"
                                                            :label="inventorySource.name"
                                                        >
                                                        </v-field>

                                                        <v-error-message
                                                            :name="'inventories[' + inventorySource.id + ']'"
                                                            v-slot="{ message }"
                                                        >
                                                            <p class="mt-1 text-xs italic text-red-600">
                                                                {{ message }}
                                                            </p>
                                                        </v-error-message>
                                                    </FormField>
    </div>
                                            </div>

                                            <!-- Images -->
                                            <div class="mb-2.5">
                                                <p class="mb-2.5 font-semibold text-gray-800 dark:text-white">
                                                    {{ $t('admin::app.catalog.products.edit.types.configurable.edit.images') }}
    </p>

                                                <v-media-images
                                                    name="images"
                                                    accepted-types=".bmp,.jpeg,.jpg,.png,.webp"
                                                    v-bind:allow-multiple="true"
                                                    :uploaded-images="variant.images"
                                                >
                                                </v-media-images>
                                            </div>

                                            <!-- Actions -->
                                            <div
                                                class="mt-2.5 text-sm font-semibold text-gray-800 dark:text-white"
                                                v-if="typeof variant.id !== 'string'"
                                            >
                                                {{ $t('admin::app.catalog.products.edit.types.configurable.edit.edit-info') }}
                                                <a
                                                    :href="`${$route('admin.catalog.products.edit', ':id')}`.replace(':id', variant.id)"
                                                    class="inline-block text-blue-500 hover:text-blue-600 hover:underline"
                                                    target="_blank"
                                                >
                                                    {{ $t('admin::app.catalog.products.edit.types.configurable.edit.edit-link-title') }}
    </a>
                                            </div>
                                        </template>
                                        <!-- Drawer Header -->

                                        <!-- Drawer Content -->

                                    </Drawer>
    </form>
                            </AdminForm>
    </div>
                    </div>
                </div>
            </div>
</template>
