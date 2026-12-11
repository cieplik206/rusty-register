<!-- hand-maintained: persisted thumbnails and local file previews. -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VMediaImageItem',
    props: ['index', 'image', 'name', 'width', 'height', 'enableSeo', 'metaName', 'acceptedTypes', 'refusalFor'],

    mounted() {
        if (this.image.file instanceof File) {
            this.setFile(this.image.file);

            this.readFile(this.image.file);
        }
    },

    methods: {
        /**
         * Open the SEO drawer of this image.
         */
        openSeoDrawer() {
            this.$refs.seoDrawer.open();
        },

        /**
         * Replace this image with the picked file, provided it is of a type and size the field accepts.
         */
        edit() {
            let imageInput = this.$refs[this.$.uid + '_imageInput_' + this.index];

            if (imageInput.files == undefined) {
                return;
            }

            const refusal = this.refusalFor(imageInput.files);

            if (refusal) {
                this.$emit('onRefusal', refusal);

                return;
            }

            if (! this.image.file_name) {
                this.image.file_name = imageInput.files[0].name.replace(/\.[^/.]+$/, '');
            }

            this.setFile(imageInput.files[0]);

            this.readFile(imageInput.files[0]);

            this.$emit('onChange');
        },

        /**
         * Ask the field to remove this image.
         */
        remove() {
            this.$emit('onRemove', this.image)
        },

        /**
         * Put the file on this image's input, so that it is submitted with the form.
         */
        setFile(file) {
            this.image.is_new = 1;

            const dataTransfer = new DataTransfer();

            dataTransfer.items.add(file);

            this.$refs[this.$.uid + '_imageInput_' + this.index].files = dataTransfer.files;
        },

        /**
         * Read the file for this image's preview.
         */
        readFile(file) {
            let reader = new FileReader();

            reader.onload = (e) => {
                this.image.preview_url = this.image.url = e.target.result;
            }

            reader.readAsDataURL(file);
        },
    }
})
</script>

<template>
            <div class="group relative grid max-h-30 min-w-30 justify-items-center overflow-hidden rounded-sm transition-all hover:border-gray-400">
                <!-- Image Preview -->
                <img
                    :src="image.preview_url ?? image.url"
                    :style="{'width': this.width, 'height': this.height}"
                />

                <div class="invisible absolute bottom-0 top-0 flex w-full flex-col justify-between bg-white p-3 opacity-80 transition-all group-hover:visible dark:bg-gray-900">
                    <!-- Image Name -->
                    <p class="break-all text-xs font-semibold text-gray-600 dark:text-gray-300">
                        {{ image.file_name }}
                    </p>

                    <!-- Actions -->
                    <div class="flex justify-between">
                        <span
                            class="icon-delete cursor-pointer rounded-md p-1.5 text-2xl hover:bg-gray-200 dark:hover:bg-gray-800"
                            @click="remove"
                        ></span>

                        <!-- Opens the seo drawer, where replacing the file is one of the options -->
                        <span
                            class="icon-edit cursor-pointer rounded-md p-1.5 text-2xl hover:bg-gray-200 dark:hover:bg-gray-800"
                            v-if="enableSeo"
                            @click="openSeoDrawer"
                        ></span>

                        <label
                            class="icon-edit cursor-pointer rounded-md p-1.5 text-2xl hover:bg-gray-200 dark:hover:bg-gray-800"
                            v-else
                            :for="$.uid + '_imageInput_' + index"
                        ></label>

                        <input
                            type="hidden"
                            :name="name + '[' + image.id + ']'"
                            v-if="! image.is_new"
                        />

                        <input
                            type="file"
                            :name="enableSeo ? name + '[' + image.id + ']' : name + '[]'"
                            class="hidden"
                            :accept="acceptedTypes"
                            :id="$.uid + '_imageInput_' + index"
                            :ref="$.uid + '_imageInput_' + index"
                            @change="edit"
                        />
                    </div>
                </div>

                <!--
                    Kept outside of the drawer, which is only rendered while open, so that the
                    metadata is submitted with the form whether the drawer was opened or not.
                -->
                <template v-if="enableSeo && metaName">
                    <input
                        type="hidden"
                        :name="metaName + '[' + image.id + '][alt_text]'"
                        :value="image.alt_text ?? ''"
                    />

                    <input
                        type="hidden"
                        :name="metaName + '[' + image.id + '][file_name]'"
                        :value="image.file_name ?? ''"
                    />
                </template>

                <!-- Image SEO Drawer -->
                <Drawer ref="seoDrawer" v-if="enableSeo"><template #header>
                        <p class="text-lg font-bold text-gray-800 dark:text-white">
                            {{ $t('admin::app.components.media.images.seo.title') }}
    </p>

                        <p class="text-xs font-medium text-gray-500 dark:text-gray-300">
                            {{ $t('admin::app.components.media.images.seo.info') }}
    </p>
                    </template><template #content>
                        <!-- Preview -->
                        <div class="mb-4 flex justify-center rounded-sm border border-gray-200 p-4 dark:border-gray-800">
                            <img
                                class="max-h-45 max-w-full rounded-sm"
                                :src="image.preview_url ?? image.url"
                            />
                        </div>

                        <!-- Alt Text -->
                        <div class="mb-4">
                            <FormLabel>
                                {{ $t('admin::app.components.media.images.seo.alt-text') }}
    </FormLabel>
                            <input
                                type="text"
                                class="w-full rounded-md border px-3 py-2.5 text-sm text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400"
                                :placeholder="($t('admin::app.components.media.images.seo.alt-text-placeholder'))"
                                v-model="image.alt_text"
                            />

                            <p class="mt-1 text-xs text-gray-500 dark:text-gray-300">
                                {{ $t('admin::app.components.media.images.seo.alt-text-info') }}
    </p>
                        </div>

                        <!-- File Name -->
                        <div class="mb-4">
                            <FormLabel>
                                {{ $t('admin::app.components.media.images.seo.file-name') }}
    </FormLabel>
                            <input
                                type="text"
                                class="w-full rounded-md border px-3 py-2.5 text-sm text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400"
                                :placeholder="($t('admin::app.components.media.images.seo.file-name-placeholder'))"
                                v-model="image.file_name"
                            />

                            <p class="mt-1 text-xs text-gray-500 dark:text-gray-300">
                                {{ $t('admin::app.components.media.images.seo.file-name-info') }}
    </p>
                        </div>

                        <!-- Replace Image -->
                        <div>
                            <FormLabel>
                                {{ $t('admin::app.components.media.images.seo.replace') }}
    </FormLabel>
                            <label
                                class="secondary-button inline-flex cursor-pointer"
                                :for="$.uid + '_imageInput_' + index"
                            >
                                {{ $t('admin::app.components.media.images.seo.replace-btn') }}
    </label>

                            <p class="mt-1 text-xs text-gray-500 dark:text-gray-300">
                                {{ $t('admin::app.components.media.images.seo.replace-info') }}
    </p>
                        </div>
                    </template><template #footer>
                        <div class="flex justify-end px-3">
                            <button
                                type="button"
                                class="primary-button"
                                @click="$refs.seoDrawer.close()"
                            >
                                {{ $t('admin::app.components.media.images.seo.done-btn') }}
    </button>
                        </div>
                    </template>

                </Drawer>
    </div>
</template>
