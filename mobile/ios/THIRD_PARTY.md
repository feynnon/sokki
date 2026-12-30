# Other people's work in Sokki for iPhone

| What                                                                                                                                    | Where                                                | License                                                                       |
| --------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------- | ----------------------------------------------------------------------------- |
| [Parakeet Keyboard](https://github.com/tgrozier25/parakeet-keyboard) by Timothy Grozier: recording inside a keyboard through a web view | `Keyboard/WebMic.swift` is based on it               | MIT, text below                                                               |
| [Hex](https://github.com/anomalyco/hex) by Christopher Langton: the recording technique Parakeet Keyboard took over                     | `Keyboard/WebMic.swift`, by way of Parakeet Keyboard | MIT, text below                                                               |
| [FluidAudio](https://github.com/FluidInference/FluidAudio) by FluidInference: runs the speech model on the Neural Engine                | Swift package, `SokkiSpeech/Package.swift`           | [Apache-2.0](https://www.apache.org/licenses/LICENSE-2.0)                     |
| fastcluster by Daniel Müllner and Google Inc.                                                                                           | comes with FluidAudio                                | BSD-2-Clause, text below                                                      |
| Speech model, see below                                                                                                                 | downloaded by the app, not in the repo               | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)                     |
| The typo fixer's words and word pairs, see below                                                                                        | built into the keyboard                              | [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), CC BY 2.0 FR |

[VivaDicta](https://github.com/n0an/VivaDicta) (MIT) was read for how it gets
around the missing microphone; none of its code is here
(`docs/research/ios-app-2026-12.md`).

## Speech model

[Parakeet Ultra](https://huggingface.co/moondream/parakeet-ultra) by Moondream,
a further trained version of
[Parakeet TDT 0.6B v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) by
NVIDIA. FluidInference
[converted it to Core ML](https://huggingface.co/FluidInference/parakeet-ultra-coreml)
and reduced its encoder to 8 bits. All three are [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Sokki changes nothing
in it.

Parakeet Keyboard also uses Parakeet CTC 110M, to spot words from a list.
Sokki doesn't.

## Words of the typo fixer

The same tables as in the Android keyboard (`../README.md`, License), derived from
[wordfreq](https://github.com/rspeer/wordfreq) by Robyn Speer and contributors
([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/)), the German and English
[Wikipedia dumps](https://dumps.wikimedia.org/) ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/)) and sentences from
[Tatoeba](https://tatoeba.org)
([CC BY 2.0 FR](https://creativecommons.org/licenses/by/2.0/fr/)).

## Parakeet Keyboard

    MIT License

    Copyright (c) 2026 Timothy Grozier

    Permission is hereby granted, free of charge, to any person obtaining a copy
    of this software and associated documentation files (the "Software"), to deal
    in the Software without restriction, including without limitation the rights
    to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    copies of the Software, and to permit persons to whom the Software is
    furnished to do so, subject to the following conditions:

    The above copyright notice and this permission notice shall be included in all
    copies or substantial portions of the Software.

    THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
    SOFTWARE.

## Hex

    MIT License

    Copyright (c) 2026 Christopher Langton

    Permission is hereby granted, free of charge, to any person obtaining a copy
    of this software and associated documentation files (the "Software"), to deal
    in the Software without restriction, including without limitation the rights
    to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    copies of the Software, and to permit persons to whom the Software is
    furnished to do so, subject to the following conditions:

    The above copyright notice and this permission notice shall be included in all
    copies or substantial portions of the Software.

    THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
    SOFTWARE.

## fastcluster

    Copyright:
      * Until package version 1.1.23: © 2011 Daniel Müllner <https://danifold.net>
      * All changes from version 1.1.24 on: © Google Inc. <https://www.google.com>
    All rights reserved.

    Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

      * Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.
      * Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

    THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
