<!-- `v-media-videos`, ported from resources/views/admin/components/media/videos.html -->
<script>
import { defineComponent } from 'vue'
import { $core, $t } from '@admin/runtime'
import VMediaVideoItem from './VMediaVideoItem.vue'

export default defineComponent({
    name: 'VMediaVideos',
    components: { VMediaVideoItem },

    props: {
        name: {
            type: String, 
            default: 'videos',
        },

        allowMultiple: {
            type: Boolean,
            default: false,
        },

        uploadedVideos: {
            type: Array,
            default: () => []
        },

        width: {
            type: String,
            default: '210px'
        },

        height: {
            type: String,
            default: '120px'
        },

        enableSeo: {
            type: Boolean,
            default: false,
        },

        metaName: {
            type: String,
            default: '',
        },

        acceptedTypes: {
            type: String,
            required: true,
        },

        maxSize: {
            type: [Number, String],
            default: 0,
        },

        errors: {
            type: Object,
            default: () => ({})
        },

        setFieldError: {
            type: Function,
        },
    },

    data() {
        return {
            videos: [],

            newVideoIndex: 0,

            clientError: '',
        }
    },

    computed: {
        /**
         * The keys of the form's errors that belong to one of this field's files.
         */
        errorKeys() {
            const toPath = key => key.replace(/\[\]$/, '').replace(/\[(.*?)\]/g, '.$1');

            const field = toPath(this.name) + '.';

            return Object.keys(this.errors).filter(key => toPath(key).startsWith(field));
        },

        /**
         * The first error the form holds for one of this field's files.
         */
        errorMessage() {
            return this.errors[this.errorKeys[0]];
        },

        /**
         * The error shown under the field, the server's for one of its files before the one found on picking.
         */
        fieldError() {
            return this.errorMessage ?? this.clientError;
        },

        /**
         * The extensions the field accepts, written for display from its accepted types.
         */
        acceptedExtensions() {
            const subtypeExtensions = {
                'svg+xml': 'svg',
                'quicktime': 'mov',
                'x-icon': 'ico',
                'vnd.microsoft.icon': 'ico',
            };

            const types = (this.acceptedTypes || '')
                .split(',')
                .map(type => type.trim().toLowerCase())
                .filter(Boolean);

            const extensions = types
                .filter(type => ! type.endsWith('*'))
                .map(type => {
                    if (! type.includes('/')) {
                        return type.replace(/^\.?/, '.');
                    }

                    const subtype = type.split('/').pop();

                    return '.' + (subtypeExtensions[subtype] ?? subtype);
                });

            const labels = extensions.length
                ? extensions
                : types.map(type => type.split('/').shift()).filter(type => type !== '*');

            return [...new Set(labels)].join(', ');
        },

        /**
         * The message shown when a picked file is not one of the accepted types.
         */
        notAllowedError() {
            return `${$t('admin::app.components.media.videos.not-allowed-error')}`.replace(':types', this.acceptedExtensions);
        },
    },

    watch: {
        fieldError(message) {
            if (message) {
                this.focusError();
            }
        },
    },

    mounted() {
        this.videos = this.uploadedVideos;

        if (this.fieldError) {
            this.focusError('instant');
        }
    },

    beforeUnmount() {
        this.clearErrors();
    },

    methods: {
        /**
         * Add the picked files to the field, provided each is of a type and size it accepts.
         */
        add() {
            let videoInput = this.$refs[this.$.uid + '_videoInput'];

            if (videoInput.files == undefined) {
                return;
            }

            this.clearErrors();

            const refusal = this.refusalFor(videoInput.files);

            if (refusal) {
                this.clientError = refusal;

                return;
            }

            videoInput.files.forEach((file, index) => {
                this.videos.push({
                    id: 'video_' + this.newVideoIndex++,
                    url: '',
                    file: file
                });
            });
        },

        /**
         * Why the files cannot be added to the field, or an empty string when they can.
         */
        refusalFor(files) {
            if (! Array.from(files).every(file => file.type.includes('video/'))) {
                return this.notAllowedError;
            }

            if (Array.from(files).some(file => this.exceedsMaxSize(file))) {
                return `${$t('admin::app.components.media.videos.size-limit-error')}`.replace(':size', this.formattedSizeLimit());
            }

            return '';
        },

        /**
         * Whether the file is larger than the field, or PHP, accepts.
         */
        exceedsMaxSize(file) {
            const limit = this.sizeLimitKilobytes();

            return limit > 0
                && file.size > limit * 1024;
        },

        /**
         * The largest file the field takes in kilobytes, the lower of its own limit and PHP's.
         */
        sizeLimitKilobytes() {
            const limits = [($core.getMaxUploadSize()), Number(this.maxSize) || 0].filter(limit => limit > 0);

            return limits.length ? Math.min(...limits) : 0;
        },

        /**
         * The size limit written for the admin, in megabytes from one megabyte up.
         */
        formattedSizeLimit() {
            const kilobytes = this.sizeLimitKilobytes();

            return kilobytes >= 1024
                ? (Math.round((kilobytes / 1024) * 10) / 10) + ' MB'
                : kilobytes + ' KB';
        },

        /**
         * Remove a video from the field.
         */
        remove(video) {
            let index = this.videos.indexOf(video);

            this.videos.splice(index, 1);

            this.clearErrors();
        },

        /**
         * Forget the errors of this field's files, which the form otherwise keeps until the page reloads.
         */
        clearErrors() {
            this.clientError = '';

            this.errorKeys.forEach(key => this.setFieldError?.(key, undefined));
        },

        /**
         * Show, under the field, why a file picked to replace an existing video was refused.
         */
        setClientError(message) {
            this.clearErrors();

            this.clientError = message;
        },

        /**
         * Bring this field's error into view when no field before it holds one. On load it jumps rather
         * than glides, so scroll anchoring keeps it there while the editors above it finish growing.
         */
        focusError(behavior = 'smooth') {
            this.$nextTick(() => {
                const errorElement = this.$el?.querySelector?.('[data-field-error]');

                if (! errorElement) {
                    return;
                }

                if (document.querySelector('[data-field-error]') !== errorElement) {
                    return;
                }

                errorElement.scrollIntoView({
                    behavior,
                    block: 'center',
                });
            });
        },
    }
})
</script>

<template>
    <!-- Panel Content -->
    <div class="grid">
        <div class="flex gap-1">
            <!-- Upload Video Button -->
            <label
                class="grid h-30 max-h-30 w-full max-w-52.5 cursor-pointer items-center justify-items-center rounded-sm border border-dashed transition-all hover:border-gray-400 dark:border-gray-800 dark:mix-blend-exclusion dark:invert"
                :class="[fieldError ? 'border border-red-500' : 'border-gray-300']"
                :for="$.uid + '_videoInput'"
                v-if="allowMultiple || videos.length == 0"
            >
                <div class="flex flex-col items-center">
                    <span class="icon-image text-2xl"></span>

                    <p class="grid text-center text-sm font-semibold text-gray-600 dark:text-gray-300">
                        {{ $t('admin::app.components.media.videos.add-video-btn') }}
                        <span
                            class="text-xs"
                            v-text="acceptedExtensions"
                        >
                        </span>
                    </p>

                    <input
                        type="file"
                        class="hidden"
                        :id="$.uid + '_videoInput'"
                        :accept="acceptedTypes"
                        :multiple="allowMultiple"
                        :ref="$.uid + '_videoInput'"
                        @change="add"
                    />
                </div>
            </label>

            <!-- Uploaded Videos -->
            <draggable
                class="flex gap-1"
                ghost-class="draggable-ghost"
                v-bind="{animation: 200}"
                :list="videos"
                item-key="id"
            >
                <template #item="{ element, index }">
                    <v-media-video-item
                        :enable-seo="enableSeo"
                        :meta-name="metaName"
                        :name="name"
                        :index="index"
                        :video="element"
                        :width="width"
                        :height="height"
                        :refusal-for="refusalFor"
                        @onRemove="remove($event)"
                        @onChange="clearErrors"
                        @onRefusal="setClientError"
                     />
                </template>
            </draggable>
        </div>

        <p
            class="mt-1 text-xs italic text-red-600"
            data-field-error
            v-if="fieldError"
            v-text="fieldError"
        >
        </p>
    </div>
</template>
