<!-- `v-media-video-item`, ported from resources/views/admin/components/media/videos.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VMediaVideoItem',
    props: ['index', 'video', 'name', 'width', 'height', 'enableSeo', 'metaName', 'refusalFor'],

    data() {
        return {
            isPlaying: false
        }
    },

    mounted() {
        if (this.video.file instanceof File) {
            this.setFile(this.video.file);

            this.readFile(this.video.file);
        }
    },

    methods: {
        /**
         * Replace this video with the picked file, provided it is a video.
         */
        edit() {
            let videoInput = this.$refs[this.$.uid + '_videoInput_' + this.index];

            if (videoInput.files == undefined) {
                return;
            }

            const refusal = this.refusalFor(videoInput.files);

            if (refusal) {
                this.$emit('onRefusal', refusal);

                return;
            }

            this.setFile(videoInput.files[0]);

            this.readFile(videoInput.files[0]);

            this.$emit('onChange');
        },

        /**
         * Ask the field to remove this video.
         */
        remove() {
            this.$emit('onRemove', this.video)
        },

        /**
         * Put the file on this video's input, so that it is submitted with the form.
         */
        setFile(file) {
            this.video.is_new = 1;

            const dataTransfer = new DataTransfer();

            dataTransfer.items.add(file);

            this.$refs[this.$.uid + '_videoInput_' + this.index].files = dataTransfer.files;
        },

        /**
         * Read the file for this video's preview.
         */
        readFile(file) {
            let reader = new FileReader();

            reader.onload = (e) => {
                this.video.url = e.target.result;
            }

            reader.readAsDataURL(file);
        },

        /**
         * Play or pause the preview of this video.
         */
        playPause() {
            let videoPreview = this.$refs.videoPreview;

            if (videoPreview.paused == true) {
                this.isPlaying = true;

                videoPreview.play();
            } else {
                this.isPlaying = false;

                videoPreview.pause();
            }
        }
    }
})
</script>

<template>
            <div class="group relative grid h-30 max-h-30 min-w-52.5 max-w-52.5 justify-items-center overflow-hidden rounded-sm border border-dashed border-gray-300 transition-all hover:border-gray-400 dark:border-gray-800">
                <!-- Video Preview -->
                <video
                    class="h-30 w-52.5 object-cover"
                    ref="videoPreview"
                    v-if="video.url.length > 0"
                >
                    <source
                        :src="video.url"
                        type="video/mp4"
                    >
                </video>

                <div class="invisible absolute bottom-0 top-0 flex w-full flex-col justify-between bg-white p-3 opacity-80 transition-all group-hover:visible dark:bg-gray-900">
                    <!-- Video Name -->
                    <p class="break-all text-xs font-semibold text-gray-600 dark:text-gray-300">
                        {{ video.file_name }}
                    </p>

                    <!-- Actions -->
                    <div class="flex justify-between">
                        <!-- Remove Button -->
                        <span
                            class="icon-delete cursor-pointer rounded-md p-1.5 text-2xl hover:bg-gray-200 dark:hover:bg-gray-800"
                            @click="remove"
                        ></span>

                        <!-- Play Pause Button -->
                        <span
                            class="cursor-pointer rounded-md p-1.5 text-2xl hover:bg-gray-200 dark:hover:bg-gray-800"
                            :class="[isPlaying ? 'icon-pause': 'icon-play']"
                            @click="playPause"
                        ></span>

                        <!-- Edit Button -->
                        <span
                            class="icon-edit cursor-pointer rounded-md p-1.5 text-2xl hover:bg-gray-200 dark:hover:bg-gray-800"
                            v-if="enableSeo"
                            @click="$refs.seoDrawer.open()"
                        ></span>

                        <label
                            class="icon-edit cursor-pointer rounded-md p-1.5 text-2xl hover:bg-gray-200 dark:hover:bg-gray-800"
                            v-else
                            :for="$.uid + '_videoInput_' + index"
                        ></label>

                        <input
                            type="hidden"
                            :name="name + '[' + video.id + ']'"
                            v-if="! video.is_new"
                        />

                        <input
                            type="file"
                            :name="enableSeo ? name + '[' + video.id + ']' : name + '[]'"
                            class="hidden"
                            accept="video/*"
                            :id="$.uid + '_videoInput_' + index"
                            :ref="$.uid + '_videoInput_' + index"
                            @change="edit"
                        />
                    </div>
                </div>

                <!--
                    Kept outside of the drawer, which is only rendered while open, so that the
                    metadata is submitted with the form whether the drawer was opened or not.
                -->
                <input
                    type="hidden"
                    :name="metaName + '[' + video.id + '][file_name]'"
                    :value="video.file_name ?? ''"
                    v-if="enableSeo && metaName"
                />

                <!-- Video SEO Drawer -->
                <Drawer ref="seoDrawer" v-if="enableSeo"><template #header>
                        <p class="text-lg font-bold text-gray-800 dark:text-white">
                            {{ $t('admin::app.components.media.videos.seo.title') }}
    </p>

                        <p class="text-xs font-medium text-gray-500 dark:text-gray-300">
                            {{ $t('admin::app.components.media.videos.seo.info') }}
    </p>
                    </template><template #content>
                        <!-- File Name -->
                        <div class="mb-4">
                            <FormLabel>
                                {{ $t('admin::app.components.media.images.seo.file-name') }}
    </FormLabel>
                            <input
                                type="text"
                                class="w-full rounded-md border px-3 py-2.5 text-sm text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400"
                                :placeholder="($t('admin::app.components.media.images.seo.file-name-placeholder'))"
                                v-model="video.file_name"
                            />

                            <p class="mt-1 text-xs text-gray-500 dark:text-gray-300">
                                {{ $t('admin::app.components.media.images.seo.file-name-info') }}
    </p>
                        </div>

                        <!-- Replace Video -->
                        <div>
                            <FormLabel>
                                {{ $t('admin::app.components.media.images.seo.replace') }}
    </FormLabel>
                            <label
                                class="secondary-button inline-flex cursor-pointer"
                                :for="$.uid + '_videoInput_' + index"
                            >
                                {{ $t('admin::app.components.media.images.seo.replace-btn') }}
    </label>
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
